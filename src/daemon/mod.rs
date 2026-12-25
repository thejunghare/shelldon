//! The background process that answers the shells.

mod connection;
mod dispatch;
mod instance;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::UnixListener;
use tokio::signal::unix::{SignalKind, signal};

use crate::{App, Config, Result};
use instance::Instance;
pub use instance::build;

/// How often the daemon checks that its socket is still there.
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// Serves requests until the process is told to stop. Returns at once when another daemon
/// already serves the same socket.
///
/// # Errors
/// When the socket can't be created.
pub async fn serve(config: Config) -> Result<()> {
    let Some(instance) = Instance::claim(&config).await? else {
        log::info!("another daemon already serves {}; exiting", config.socket.display());
        return Ok(());
    };
    let listener = instance.listen()?;
    log::info!("shelldon {} listening on {}", crate::VERSION, config.socket.display());

    let app = App::new(config);
    tokio::select! {
        () = accept(&listener, &app) => {}
        stopped = stop_signal() => stopped?,
        () = replaced(&instance) => log::info!("the socket is gone; exiting"),
    }
    instance.release();
    Ok(())
}

async fn accept(listener: &UnixListener, app: &Arc<App>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(connection::handle(stream, Arc::clone(app)));
            }
            Err(error) => {
                log::warn!("couldn't accept a connection: {error}");
                tokio::time::sleep(Duration::from_millis(100)).await; // such as too many open files
            }
        }
    }
}

/// Completes when the process is asked to stop.
async fn stop_signal() -> Result<()> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
    Ok(())
}

/// Completes when the socket was deleted or taken over. Nobody can reach this daemon then,
/// and it must not keep a new one from starting.
async fn replaced(instance: &Instance) {
    while instance.owns_socket() {
        tokio::time::sleep(CHECK_EVERY).await;
    }
}

/// Runs [`serve`], logging to the log file, or to the terminal with `foreground`.
///
/// # Errors
/// When the log or the socket can't be created.
pub fn run(config: Config, foreground: bool) -> Result<()> {
    start_log(&config.log_file, foreground)?;
    // Closing the terminal that started the daemon must not stop it. This fails when it's
    // already on its own, which is just as well.
    let _ = rustix::process::setsid();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let served = runtime.block_on(serve(config));
    runtime.shutdown_background(); // a request that is still running can't be answered now
    served
}

fn start_log(file: &Path, foreground: bool) -> Result<()> {
    let mut log = env_logger::Builder::new();
    log.filter_level(log::LevelFilter::Warn).filter_module("shelldon", log::LevelFilter::Info);
    if !foreground {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let file = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
        log.target(env_logger::Target::Pipe(Box::new(file)));
    }
    log.init();
    Ok(())
}
