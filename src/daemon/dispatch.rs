//! Which part of Shelldon answers which request.

use std::path::Path;
use std::sync::Arc;

use super::build;
use crate::protocol::{Kind, Request};
use crate::{App, Result, ask, habits, predict, project};

const FORGOTTEN: &str = "Forgotten. Shelldon starts learning again from now; AIT_LEARN=0 stops it.";

/// The reply to a request.
pub(super) async fn dispatch(app: &Arc<App>, request: Request) -> Result<String> {
    let Request { kind, cwd, payload } = request;
    match kind {
        Kind::Explain { columns } => ask::explain(app, &payload, &cwd, columns).await,
        Kind::Generate => Ok(ask::generate(app, &payload, &cwd).await?.to_string()),
        Kind::Why { columns } => Ok(ask::why(app, &payload, &cwd, columns).await?.to_string()),
        Kind::Suggest => Ok(ask::suggest(app, &payload, &cwd).await?.unwrap_or_default()),
        Kind::Complete => Ok(ask::complete(app, &payload, &cwd).await?.unwrap_or_default()),
        Kind::Models => app.llm.probe().await,
        _ => app.blocking(move |app| on_this_mac(app, kind, &payload, &cwd)).await?,
    }
}

/// Requests that need no model.
fn on_this_mac(app: &App, kind: Kind, payload: &str, cwd: &Path) -> Result<String> {
    let config = &app.config;
    Ok(match kind {
        Kind::Ping => format!("pong {} ({}) build={}", crate::VERSION, app.llm.status(), build()),
        Kind::Use => app.llm.switch_to(payload)?,
        Kind::Providers => app.llm.menu(),
        Kind::Next => predict::reply(app.sources(), payload, cwd),
        Kind::Menu => predict::menu(app.sources(), payload, cwd),
        Kind::Here { columns } => {
            let venv = (!payload.is_empty()).then(|| Path::new(payload));
            project::page(cwd, &config.home, venv, config.theme(), columns)
        }
        Kind::Me { columns } => habits::page(&app.habits, config, columns),
        Kind::Forget => {
            app.habits.forget();
            FORGOTTEN.to_owned()
        }
        // Answered by `dispatch`.
        Kind::Explain { .. }
        | Kind::Generate
        | Kind::Why { .. }
        | Kind::Suggest
        | Kind::Complete
        | Kind::Models => String::new(),
    })
}
