//! What's known about each provider.

mod cloud;
mod local;

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use reqwest::Url;

use crate::Env;

/// One OpenAI-compatible provider.
#[derive(Debug, Clone)]
pub(super) struct Spec {
    /// What you type: `ait use <name>`.
    pub(super) name: &'static str,
    /// What messages call it.
    pub(super) label: &'static str,
    /// Where its API is.
    pub(super) base_url: String,
    /// The variable that sets its model.
    pub(super) model_variable: String,
    /// The model to try first.
    pub(super) default: Option<&'static str>,
    /// Models to try when its list can't be fetched.
    pub(super) fallbacks: &'static [&'static str],
    /// How long one model may take.
    pub(super) attempt_timeout: Duration,
    /// How long all attempts together may take; the shell waits 60 seconds.
    pub(super) budget: Duration,
    pub(super) hosting: Hosting,
}

/// Where the models run.
#[derive(Debug, Clone, Copy)]
pub(super) enum Hosting {
    /// Someone else's computers; needs a key.
    Cloud {
        /// Where to get a key.
        signup: &'static str,
        /// How ids of models that cost nothing end, where only some do.
        free_suffix: Option<&'static str>,
        /// Extra headers it asks for.
        headers: &'static [(&'static str, &'static str)],
    },
    /// A server you run: no key, never "busy", but a cold model takes a while to load.
    Local {
        /// How to start it.
        start: &'static str,
        /// How to get a model.
        get_models: &'static str,
    },
}

/// Every provider, in the order they are listed.
pub(super) fn specs(env: &Env) -> Vec<Spec> {
    cloud::specs(env).into_iter().chain(local::specs(env)).collect()
}

impl Spec {
    pub(super) fn is_local_server(&self) -> bool {
        matches!(self.hosting, Hosting::Local { .. })
    }

    /// Whether it's a server on this Mac, rather than a lab machine on the network.
    pub(super) fn is_on_this_mac(&self) -> bool {
        let host =
            Url::parse(&self.base_url).ok().and_then(|url| url.host_str().map(str::to_owned));
        self.is_local_server()
            && host.is_some_and(|host| matches!(&*host, "localhost" | "127.0.0.1" | "[::1]"))
    }

    /// Whether something answers at a local server's port.
    pub(super) fn is_running(&self) -> bool {
        let Ok(url) = Url::parse(&self.base_url) else { return false };
        let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
            return false;
        };
        let addresses = (host.trim_matches(['[', ']']), port).to_socket_addrs();
        self.is_local_server()
            && addresses.into_iter().flatten().any(|address| {
                TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok()
            })
    }

    pub(super) fn unreachable(&self, why: &str) -> String {
        match self.hosting {
            Hosting::Cloud { .. } => format!("{} API unreachable: {why}", self.label),
            Hosting::Local { start, .. } => format!("{} isn't running. {start}", self.label),
        }
    }

    pub(super) fn rejected_key(&self) -> String {
        match self.hosting {
            Hosting::Cloud { signup, .. } => format!(
                "{} rejected your key. Create one at {signup}, then run `ait key`.",
                self.label
            ),
            Hosting::Local { .. } => format!(
                "{} wants a key. Set AIT_{}_API_KEY, then run `ait restart`.",
                self.label,
                self.name.to_uppercase()
            ),
        }
    }

    pub(super) fn no_models(&self) -> String {
        match self.hosting {
            Hosting::Cloud { .. } => {
                format!("{} has no models to use. Run `ait models`.", self.label)
            }
            Hosting::Local { get_models, .. } => {
                format!("{} has no model to use yet. {get_models}", self.label)
            }
        }
    }

    /// What to do when every model was tried in vain.
    pub(super) fn all_busy(&self, tried: usize) -> String {
        let label = self.label;
        match self.hosting {
            Hosting::Cloud { .. } => {
                format!(
                    "{label}'s models are busy right now (tried {tried}). {}",
                    self.busy_advice()
                )
            }
            Hosting::Local { .. } => {
                format!("No {label} model answered in time (tried {tried}). {}", self.busy_advice())
            }
        }
    }

    pub(super) fn busy_advice(&self) -> &'static str {
        match self.hosting {
            Hosting::Cloud { .. } => "Try again in a minute, or run `ait models` to find others.",
            Hosting::Local { .. } => {
                "The first request loads the model into memory, so try again in a moment, or use \
                 a smaller model."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_servers_run_here_and_say_how_to_start() {
        for spec in local::specs(&Env::default()) {
            assert!(spec.is_on_this_mac(), "{}", spec.name);
            assert!(spec.unreachable("").contains(spec.label), "{}", spec.name);
        }
    }

    #[test]
    fn a_lab_machine_is_not_this_mac() {
        let env = Env::from([("AIT_OLLAMA_URL", "http://lab.local:11434/")]);
        let specs = specs(&env);
        let ollama = specs.iter().find(|spec| spec.name == "ollama").unwrap();
        assert_eq!(ollama.base_url, "http://lab.local:11434/v1");
        assert!(ollama.is_local_server() && !ollama.is_on_this_mac());
    }
}
