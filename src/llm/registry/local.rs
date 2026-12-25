//! Model servers on this Mac: no key, and nothing leaves it.

use std::time::Duration;

use super::{Hosting, Spec};
use crate::Env;

struct Local {
    name: &'static str,
    label: &'static str,
    port: u16,
    start: &'static str,
    get_models: &'static str,
    fallbacks: &'static [&'static str],
}

const LOCALS: [Local; 9] = [
    Local {
        name: "ollama",
        label: "Ollama",
        port: 11434,
        start: "Open the Ollama app (or run `ollama serve`), or install it: brew install ollama",
        get_models: "Run: ollama pull llama3.2:3b",
        fallbacks: &[],
    },
    Local {
        name: "lmstudio",
        label: "LM Studio",
        port: 1234,
        start: "Open LM Studio > Developer > Start server (or run `lms server start`).",
        get_models: "Download a model in LM Studio (MLX models are fastest on Apple Silicon).",
        fallbacks: &[],
    },
    // The next four serve one model on port 8080, and accept any model name for it.
    Local {
        name: "mlx",
        label: "mlx-lm",
        port: 8080,
        start: "Start it: mlx_lm.server --model mlx-community/Llama-3.2-3B-Instruct-4bit \
                (install: pip install mlx-lm)",
        get_models: "Start mlx_lm.server with --model <a model from huggingface.co/mlx-community>.",
        fallbacks: &["default_model"],
    },
    Local {
        name: "llamacpp",
        label: "llama.cpp",
        port: 8080,
        start: "Start it: llama-server -m <model.gguf> --port 8080 (install: brew install llama.cpp)",
        get_models: "Start llama-server with -m <model.gguf>.",
        fallbacks: &["default"],
    },
    Local {
        name: "llamafile",
        label: "llamafile",
        port: 8080,
        start: "Run your .llamafile; it serves on port 8080.",
        get_models: "Run a .llamafile from github.com/Mozilla-Ocho/llamafile.",
        fallbacks: &["default"],
    },
    Local {
        name: "localai",
        label: "LocalAI",
        port: 8080,
        start: "Start LocalAI on port 8080 (see localai.io).",
        get_models: "Install a model in LocalAI's gallery.",
        fallbacks: &[],
    },
    Local {
        name: "jan",
        label: "Jan",
        port: 1337,
        start: "Open Jan > Settings > Local API Server > Start server.",
        get_models: "Download and start a model in Jan.",
        fallbacks: &[],
    },
    Local {
        name: "gpt4all",
        label: "GPT4All",
        port: 4891,
        start: "Open GPT4All > Settings > Enable Local API Server.",
        get_models: "Download a model in GPT4All.",
        fallbacks: &[],
    },
    // exo joins several Macs into one cluster, so models too big for one Mac can run.
    Local {
        name: "exo",
        label: "exo",
        port: 52415,
        start: "Start exo on each Mac in the cluster: exo (see github.com/exo-explore/exo).",
        get_models: "Pick a model in exo's web UI at localhost:52415.",
        fallbacks: &[],
    },
];

/// Every local server, with what the environment changes about it.
pub(super) fn specs(env: &Env) -> Vec<Spec> {
    LOCALS.iter().map(|local| spec(local, env)).collect()
}

fn spec(local: &Local, env: &Env) -> Spec {
    let upper = local.name.to_uppercase();
    let usual = format!("http://localhost:{}", local.port);
    let url = env.get(&format!("AIT_{upper}_URL")).unwrap_or(&usual);
    Spec {
        name: local.name,
        label: local.label,
        base_url: format!("{}/v1", url.trim_end_matches('/')),
        model_variable: format!("AIT_{upper}_MODEL"),
        default: None,
        fallbacks: local.fallbacks,
        attempt_timeout: env.seconds(&format!("AIT_{upper}_TIMEOUT"), 50.0),
        budget: Duration::from_secs(55),
        hosting: Hosting::Local { start: local.start, get_models: local.get_models },
    }
}
