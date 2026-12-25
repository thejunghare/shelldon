//! Every provider against a fake server shaped like its real API.

use serde_json::json;

use super::*;
use crate::testing::{FakeModel, Reply};

/// `Llm` talking to `model` as one provider.
fn llm_as(provider: &str, key: &str, model: &FakeModel, more: &[(&str, &str)]) -> Arc<Llm> {
    let upper = provider.to_uppercase();
    let (key_name, url_name) = match slot_of(provider) {
        Some(slot) => (slot.variable.to_owned(), format!("AIT_{upper}_BASE_URL")),
        None => (format!("AIT_{upper}_API_KEY"), format!("AIT_{upper}_URL")),
    };
    let mut vars = vec![("AIT_PROVIDER", provider), (&key_name, key), (&url_name, &model.url)];
    vars.extend(more);
    Arc::new(Llm::new(&model.config(&vars)))
}

async fn ask(llm: &Arc<Llm>, task: Task) -> crate::Result<Answer> {
    let prompt = Prompt { task, system: "sys", user: "user".into(), max_tokens: 100 };
    llm.complete(prompt).await
}

fn asked(model: &FakeModel) -> Vec<String> {
    model.chats().iter().map(|asked| asked.model().to_owned()).collect()
}

// --- NVIDIA: stale model names and a busy free tier, as seen with a real key ---

const NVIDIA: [&str; 6] = [
    "openai/gpt-oss-20b",
    "nvidia/nemotron-3-super-120b-a12b",
    "nv-embedqa-e5-v5",
    "meta/llama-3.2-11b-vision-instruct",
    "meta/llama-3.1-8b-instruct",
    "qwen/qwen3-235b-a22b",
];
const LLAMA: &str = "meta/llama-3.1-8b-instruct";
const QWEN: &str = "qwen/qwen3-235b-a22b";

fn nvidia(busy: &'static [&'static str]) -> FakeModel {
    FakeModel::serving(move |asked| match asked.model() {
        "" => Reply::models(&NVIDIA),
        model if busy.contains(&model) => {
            let message = "ResourceExhausted: Worker local total request limit reached (16/16)";
            Reply::Json(503, json!({"detail": {"message": message, "code": 503}}))
        }
        "openai/gpt-oss-20b" => Reply::Never,
        LLAMA => Reply::saying("ok"),
        _ => Reply::Json(404, json!({"detail": "Function not found for account"})),
    })
}

fn llm_as_nvidia(model: &FakeModel, more: &[(&str, &str)]) -> Arc<Llm> {
    let mut vars = vec![("AIT_NVIDIA_TIMEOUT", "0.3")];
    vars.extend(more);
    llm_as("nvidia", "nvapi-test", model, &vars)
}

#[tokio::test]
async fn probe_uses_the_live_list_and_remembers_the_winner() {
    let model = nvidia(&[]);
    let out = llm_as_nvidia(&model, &[]).probe().await.unwrap();
    for text in [
        "meta/llama-3.1-8b-instruct         ✓ works",
        "✗ not available for your account",
        "✗ did not answer within 0s",
        "Using meta/llama-3.1-8b-instruct from now on",
    ] {
        assert!(out.contains(text), "{text} not in {out}");
    }
    let tried = asked(&model).join(" ");
    assert!(!tried.contains("embedqa") && !tried.contains("vision")); // not chat models
    let restarted = llm_as_nvidia(&model, &[]);
    assert!(restarted.status().ends_with(LLAMA), "{}", restarted.status());
}

#[tokio::test]
async fn requests_fall_back_through_the_list() {
    let model = nvidia(&[]);
    let answer = ask(&llm_as_nvidia(&model, &[]), Task::Explain).await.unwrap();
    assert_eq!(answer, Answer { text: "ok".into(), model: LLAMA.into() });
    assert_eq!(asked(&model)[0], "openai/gpt-oss-20b"); // the default is tried first
}

#[tokio::test]
async fn a_busy_model_is_skipped_for_a_while() {
    let model = nvidia(&[QWEN]);
    model.home.write(".cache/ai-terminal/nvidia.json", &json!({"model": QWEN}).to_string());
    let llm = llm_as_nvidia(&model, &[]);
    let answer = ask(&llm, Task::Generate).await.unwrap();
    assert_eq!((answer.model.as_str(), asked(&model)[0].as_str()), (LLAMA, QWEN));
    let state = llm.compat("nvidia").unwrap();
    let next = state.preferred(Task::Why);
    assert_eq!(next.as_deref(), Some(LLAMA));
    ask(&llm, Task::Generate).await.unwrap();
    assert_eq!(asked(&model).iter().filter(|model| *model == QWEN).count(), 1);
}

#[tokio::test]
async fn all_busy_gives_a_plain_message() {
    let model = nvidia(&NVIDIA);
    let error = ask(&llm_as_nvidia(&model, &[]), Task::Generate).await.unwrap_err().to_string();
    assert!(error.contains("busy right now") && !error.contains('{'), "{error}");
}

#[test]
fn a_model_from_the_environment_wins() {
    let model = nvidia(&[]);
    model.home.write(".cache/ai-terminal/nvidia.json", &json!({"model": LLAMA}).to_string());
    let llm = llm_as_nvidia(&model, &[("AIT_NVIDIA_EXPLAIN_MODEL", "my/choice")]);
    assert_eq!(llm.status(), "nvidia, explain model my/choice");
}

#[test]
fn small_models_rank_first() {
    let model = nvidia(&[]);
    let llm = llm_as_nvidia(&model, &[]);
    let ranked = llm.compat("nvidia").unwrap().rank(&NVIDIA.map(str::to_owned));
    let place = |name: &str| ranked.iter().position(|model| model == name);
    assert!(place(LLAMA) < place(QWEN));
    assert_eq!(place("nv-embedqa-e5-v5"), None);
}

// --- OpenRouter: free models first, and errors inside a 200 ---

const SMALL: &str = "mistralai/mistral-small-3.2:free";
const PAID: &str = "anthropic/claude-sonnet-5-5";

fn openrouter() -> FakeModel {
    FakeModel::serving(|asked| match asked.model() {
        "" => Reply::models(&[
            PAID,
            "openai/gpt-oss-20b:free",
            "meta-llama/llama-3.3-70b-instruct:free",
            SMALL,
            "openai/text-embedding-3-small",
        ]),
        SMALL => Reply::saying("fine"),
        "openai/gpt-oss-20b:free" => {
            Reply::Json(200, json!({"error": {"code": 429, "message": "Rate limit exceeded"}}))
        }
        model if model.ends_with(":free") => {
            Reply::Json(429, json!({"error": {"message": "free-models-per-day"}}))
        }
        _ => Reply::Json(402, json!({"error": {"message": "Insufficient credits"}})),
    })
}

#[tokio::test]
async fn cascades_past_rate_limits_to_a_working_free_model() {
    let model = openrouter();
    let answer = ask(&llm_as("openrouter", "sk-or-x", &model, &[]), Task::Explain).await.unwrap();
    assert_eq!(answer, Answer { text: "fine".into(), model: SMALL.into() });
    assert!(!asked(&model).contains(&PAID.to_owned())); // never needed
}

#[tokio::test]
async fn a_chosen_model_without_credits_moves_on() {
    let model = openrouter();
    let llm = llm_as("openrouter", "sk-or-x", &model, &[("AIT_OPENROUTER_MODEL", PAID)]);
    assert_eq!(ask(&llm, Task::Why).await.unwrap().model, SMALL);
    assert_eq!(asked(&model)[0], PAID);
}

// --- Ollama ---

fn ollama(models: &'static [&'static str]) -> FakeModel {
    FakeModel::serving(move |asked| {
        assert_eq!(asked.authorization, None); // no key for local models
        if asked.model().is_empty() { Reply::models(models) } else { Reply::saying("hi") }
    })
}

#[tokio::test]
async fn uses_the_smallest_installed_model() {
    let model = ollama(&["nomic-embed-text:latest", "qwen2.5-coder:7b", "llama3.2:3b"]);
    let llm = llm_as("ollama", "", &model, &[]);
    assert_eq!(ask(&llm, Task::Generate).await.unwrap().model, "llama3.2:3b");
    assert!(llm.is_local().unwrap());
}

#[tokio::test]
async fn says_how_to_get_a_model_when_there_is_none() {
    let model = ollama(&["nomic-embed-text:latest"]);
    let error = ask(&llm_as("ollama", "", &model, &[]), Task::Generate).await.unwrap_err();
    assert!(error.to_string().contains("ollama pull"), "{error}");
}

#[tokio::test]
async fn a_server_that_is_not_running() {
    let model = ollama(&[]);
    let nowhere = ("AIT_OLLAMA_URL", "http://127.0.0.1:9");
    let llm = llm_as("ollama", "", &model, &[nowhere]);
    let error = ask(&llm, Task::Generate).await.unwrap_err().to_string();
    assert!(error.starts_with("Ollama isn't running."), "{error}");
}

#[test]
fn switching_providers() {
    let model = ollama(&["llama3.2:3b"]);
    let url = ("AIT_OLLAMA_URL", model.url.as_str());
    let config = model.config(&[url, ("OPENROUTER_API_KEY", "sk-or-v1-x")]);
    let llm = Llm::new(&config);
    assert!(llm.switch_to(" Ollama ").unwrap().starts_with("Switched to ollama. "));
    assert!(llm.switch_to("groq").unwrap().contains("isn't ready yet: No groq API key"));
    assert!(llm.switch_to("bogus").is_err());
    llm.switch_to("ollama").unwrap();
    assert!(Llm::new(&config).status().starts_with("ollama,")); // survives a restart
    llm.switch_to("auto").unwrap();
    assert!(llm.status().starts_with("openrouter,")); // keys before local servers
    let menu = llm.menu();
    let lines: Vec<_> = menu.lines().collect();
    assert_eq!(lines[0], "auto\x1fFirst available\x1f");
    assert_eq!(lines[1], "openrouter\x1fkey saved\x1fReady to use");
    assert_eq!(lines[2], "ollama\x1fon this Mac\x1fReady to use");
}

// --- each provider, one by one ---

/// Provider, key ("" for local servers), its list of models (null: it has none), and the
/// model expected to answer.
fn cases() -> Vec<(&'static str, &'static str, serde_json::Value, &'static str)> {
    let list =
        |ids: &[&str]| json!({"data": ids.iter().map(|id| json!({"id": id})).collect::<Vec<_>>()});
    let free = "meta-llama/llama-3.3-70b-instruct:free";
    let turbo = "meta-llama/Llama-3.3-70B-Instruct-Turbo";
    let fireworks = "accounts/fireworks/models/llama-v3p1-8b-instruct";
    let coder = "mlx-community/qwen2.5-coder-7b-instruct-4bit";
    let file = "Llama-3.2-3B-Instruct.Q6_K.llamafile";
    let bare = json!([{"id": "black-forest-labs/FLUX.1-schnell", "type": "image"},
                      {"id": turbo, "type": "chat"}]);
    let instant = "llama-3.1-8b-instant";
    vec![
        ("openrouter", "sk-or-v1-x", list(&[free]), free),
        ("groq", "gsk_x", list(&["whisper-large-v3", instant]), instant),
        ("cerebras", "csk-x", list(&["llama3.1-8b"]), "llama3.1-8b"),
        (
            "gemini",
            "AIzaX",
            list(&["models/text-embedding-004", "models/gemini-2.5-flash"]),
            "gemini-2.5-flash",
        ),
        ("together", "tok", bare, turbo),
        ("fireworks", "fw_x", list(&[fireworks]), fireworks),
        ("nvidia", "nvapi-x", list(&["openai/gpt-oss-20b"]), "openai/gpt-oss-20b"),
        ("ollama", "", list(&["nomic-embed-text", "llama3.2:3b"]), "llama3.2:3b"),
        ("lmstudio", "", list(&[coder]), coder),
        ("mlx", "", json!(null), "default_model"), // mlx_lm.server may not list models
        ("llamacpp", "", json!(null), "default"),  // llama-server serves its one model
        ("llamafile", "", list(&[file]), file),
        ("localai", "", list(&["phi-3-mini"]), "phi-3-mini"),
        ("jan", "", list(&["llama3.2-3b-instruct"]), "llama3.2-3b-instruct"),
        ("gpt4all", "", list(&["Llama 3.2 3B Instruct"]), "Llama 3.2 3B Instruct"),
        ("exo", "", list(&["llama-3.2-3b"]), "llama-3.2-3b"),
    ]
}

#[tokio::test]
async fn each_provider_answers() {
    for (provider, key, catalog, expected) in cases() {
        let model = FakeModel::serving(move |asked| match asked.path.ends_with("/models") {
            true if catalog.is_null() => Reply::Json(404, json!({})),
            true => Reply::Json(200, catalog.clone()),
            false => Reply::saying("<think>hm</think>\nhi"),
        });
        let answer = ask(&llm_as(provider, key, &model, &[]), Task::Explain).await.unwrap();
        assert_eq!((&*answer.text, &*answer.model), ("hi", expected), "{provider}");
        let sent = model.chats().pop().unwrap().authorization;
        let want = (!key.is_empty()).then(|| format!("Bearer {key}"));
        assert_eq!(sent, want, "{provider}");
    }
}

#[test]
fn the_cases_cover_every_provider() {
    let covered: Vec<_> = cases().into_iter().map(|case| case.0).collect();
    let specs = registry::specs(&crate::Env::default());
    assert_eq!(covered, specs.iter().map(|spec| spec.name).collect::<Vec<_>>());
}

#[test]
fn automatic_choice_tries_keys_before_local_servers() {
    let with_keys = choice::AUTO.iter().take_while(|name| slot_of(name).is_some()).count();
    assert_eq!(with_keys, SLOTS.len());
}

#[tokio::test]
async fn a_rejected_key_says_what_to_do() {
    let model = FakeModel::serving(|_| Reply::Json(401, json!({"error": "bad key"})));
    let error = ask(&llm_as("groq", "gsk_x", &model, &[]), Task::Explain).await.unwrap_err();
    let want = "Groq rejected your key. Create one at console.groq.com/keys, then run `ait key`.";
    assert_eq!(error.to_string(), want);
}

#[tokio::test]
async fn models_that_refuse_the_effort_setting_are_asked_without_it() {
    let model = FakeModel::new(|asked| match asked.body.get("reasoning_effort") {
        Some(_) => Reply::Json(400, json!({"error": "unknown field"})),
        None => Reply::saying("ok"),
    });
    let llm = llm_as("groq", "gsk_x", &model, &[("AIT_GROQ_MODEL", "gpt-oss-20b")]);
    assert_eq!(ask(&llm, Task::Explain).await.unwrap().model, "gpt-oss-20b");
    assert_eq!(asked(&model).len(), 2);
}

// --- Anthropic ---

#[tokio::test]
async fn anthropic_answers_and_explains_errors() {
    let model = FakeModel::serving(|asked| match asked.body["system"].as_str() {
        Some("sys") => {
            let blocks =
                json!([{"type": "thinking", "thinking": "hm"}, {"type": "text", "text": "hi"}]);
            Reply::Json(200, json!({"content": blocks}))
        }
        _ => Reply::Json(401, json!({"error": {"message": "invalid x-api-key"}})),
    });
    let vars = [("ANTHROPIC_API_KEY", "sk-ant-x"), ("ANTHROPIC_BASE_URL", model.url.as_str())];
    let llm = Arc::new(Llm::new(&model.config(&vars)));
    assert_eq!(ask(&llm, Task::Explain).await.unwrap().text, "hi");
    assert!(!llm.is_local().unwrap());
    let prompt = Prompt { task: Task::Why, system: "", user: String::new(), max_tokens: 1 };
    let error = llm.complete(prompt).await.unwrap_err().to_string();
    assert_eq!(error, "Claude API error: invalid x-api-key");
}
