//! What can be typed after `ait`.

use clap::{CommandFactory, Parser, Subcommand};

/// SI help inside your normal prompt.
#[derive(Debug, Parser)]
#[command(name = "ait", version, disable_help_subcommand = true)]
pub(super) struct Args {
    #[command(subcommand)]
    pub(super) task: Option<Task>,
}

/// A short reminder of the commands.
pub(super) fn usage() -> String {
    Args::command().render_help().to_string()
}

#[derive(Debug, Subcommand)]
pub(super) enum Task {
    /// Start the daemon
    Start,
    /// Stop the daemon
    Stop,
    /// Restart the daemon
    Restart,
    /// Show whether it runs, and with which provider and model
    Status,
    /// Save an API key in the Keychain; the provider is detected from it
    Key {
        /// Only needed for keys that don't show whose they are (Together)
        provider: Option<String>,
    },
    /// Choose the AI provider
    Use {
        /// A provider, or auto for the first available
        provider: Option<String>,
    },
    /// Find the fastest model that works
    Models,
    /// Explain a command
    Explain {
        /// The command line
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// Describe the project in this folder
    Here,
    /// Show how you use the terminal
    Me,
    /// Delete what was learned about how you use the terminal
    Forget,
    /// Explain why the last command failed (needs the shell plugin)
    Why,
    /// Turn suggestions on, off or to history only (needs the shell plugin)
    Suggest {
        /// on, history or off
        mode: Option<String>,
    },
    /// Show the end of the daemon's log
    Log,
    /// Check the setup
    Doctor,
    /// Get the latest version
    Update,

    /// Run the daemon in this process
    #[command(hide = true)]
    Daemon {
        /// Log to the terminal instead of the log file
        #[arg(long)]
        foreground: bool,
    },
    /// Start the daemon, or replace one from an older build
    #[command(hide = true)]
    Refresh,
    /// Send one request; the payload is read from standard input
    #[command(hide = true)]
    Request {
        /// Such as generate or explain:120
        kind: String,
        /// Start the daemon if it isn't running
        #[arg(long)]
        start: bool,
    },
    /// Show a menu and print the choice
    #[command(hide = true)]
    Menu {
        #[command(subcommand)]
        menu: MenuKind,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub(super) enum MenuKind {
    /// What `ait` can do
    Actions,
    /// AI providers
    Providers,
    /// Commands you might want now
    Next {
        /// Status, last command and virtual environment
        payload: String,
        /// What to search for at first
        #[arg(default_value = "", allow_hyphen_values = true)]
        query: String,
    },
}
