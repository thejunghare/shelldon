//! Cloud APIs, used with your own key.

use std::time::Duration;

use super::{Hosting, Spec};
use crate::Env;

struct Cloud {
    name: &'static str,
    label: &'static str,
    url: &'static str,
    signup: &'static str,
    models: &'static [&'static str], // the first is the default; the rest are fallbacks
}

const CLOUDS: [Cloud; 7] = [
    Cloud {
        name: "openrouter",
        label: "OpenRouter",
        url: "https://openrouter.ai/api/v1",
        signup: "openrouter.ai/keys",
        models: &[],
    },
    // Groq and Cerebras run models on their own chips: the fastest answers available.
    Cloud {
        name: "groq",
        label: "Groq",
        url: "https://api.groq.com/openai/v1",
        signup: "console.groq.com/keys",
        models: &["llama-3.1-8b-instant", "llama-3.3-70b-versatile"],
    },
    Cloud {
        name: "cerebras",
        label: "Cerebras",
        url: "https://api.cerebras.ai/v1",
        signup: "cloud.cerebras.ai",
        models: &["llama3.1-8b", "llama-3.3-70b"],
    },
    Cloud {
        name: "gemini",
        label: "Gemini",
        url: "https://generativelanguage.googleapis.com/v1beta/openai",
        signup: "aistudio.google.com/apikey",
        models: &["gemini-2.5-flash", "gemini-2.5-flash-lite"],
    },
    Cloud {
        name: "together",
        label: "Together",
        url: "https://api.together.xyz/v1",
        signup: "api.together.ai/settings/api-keys",
        models: &["meta-llama/Llama-3.3-70B-Instruct-Turbo"],
    },
    Cloud {
        name: "fireworks",
        label: "Fireworks",
        url: "https://api.fireworks.ai/inference/v1",
        signup: "fireworks.ai/account/api-keys",
        models: &["accounts/fireworks/models/llama-v3p1-8b-instruct"],
    },
    Cloud {
        name: "nvidia",
        label: "NVIDIA",
        url: "https://integrate.api.nvidia.com/v1",
        signup: "build.nvidia.com",
        models: &["openai/gpt-oss-20b", "meta/llama-3.1-8b-instruct"],
    },
];

/// Every cloud provider, with what the environment changes about it.
pub(super) fn specs(env: &Env) -> Vec<Spec> {
    CLOUDS.iter().map(|cloud| spec(cloud, env)).collect()
}

fn spec(cloud: &Cloud, env: &Env) -> Spec {
    let upper = cloud.name.to_uppercase();
    let (free_suffix, headers): (_, &[_]) = match cloud.name {
        "openrouter" => (
            Some(":free"),
            // Its optional headers that say which app is asking.
            &[("HTTP-Referer", "https://github.com/thejunghare/shelldon"), ("X-Title", "Shelldon")],
        ),
        _ => (None, &[]),
    };
    let model_variable = match cloud.name {
        "nvidia" => "AIT_NVIDIA_EXPLAIN_MODEL".to_owned(), // its name before there were others
        _ => format!("AIT_{upper}_MODEL"),
    };
    Spec {
        name: cloud.name,
        label: cloud.label,
        base_url: env.get(&format!("AIT_{upper}_BASE_URL")).unwrap_or(cloud.url).to_owned(),
        model_variable,
        default: cloud.models.first().copied(),
        fallbacks: cloud.models,
        attempt_timeout: env.seconds(&format!("AIT_{upper}_TIMEOUT"), 20.0),
        budget: Duration::from_secs(50),
        hosting: Hosting::Cloud { signup: cloud.signup, free_suffix, headers },
    }
}
