//! One request and its reply.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

use super::dispatch::dispatch;
use crate::protocol::{ERROR_PREFIX, Request};
use crate::{App, Error, Result};

const LARGEST: usize = 256 * 1024;
const READ_LIMIT: Duration = Duration::from_secs(5);
const FIELDS: usize = 3;

/// Answers one connection and closes it. Nothing that goes wrong here reaches the others.
pub(super) async fn handle(mut stream: UnixStream, app: Arc<App>) {
    let reply = match answer(&mut stream, &app).await {
        Ok(Some(reply)) => reply,
        Ok(None) => return,
        Err(error) => {
            log::warn!("{error}");
            format!("{ERROR_PREFIX}{error}")
        }
    };
    // The shell may have stopped waiting because you kept typing.
    let sent = async {
        stream.write_all(reply.as_bytes()).await?;
        stream.shutdown().await
    };
    if let Err(error) = sent.await {
        log::debug!("nobody waited for the reply: {error}");
    }
}

/// The reply, or `None` for someone who only looked whether the daemon is there.
async fn answer(stream: &mut UnixStream, app: &Arc<App>) -> Result<Option<String>> {
    let bytes = tokio::time::timeout(READ_LIMIT, read(stream))
        .await
        .map_err(|_| Error::Protocol("the request never ended".to_owned()))??;
    if bytes.is_empty() {
        return Ok(None);
    }
    let request = Request::decode(&bytes)?;
    if !request.kind.is_frequent() {
        log::info!("request {}", request.kind);
    }
    dispatch(app, request).await.map(Some)
}

/// Reads until the last field has ended. Empty when nothing was sent at all.
async fn read(stream: &mut UnixStream) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut ended = 0;
    while ended < FIELDS {
        let start = bytes.len();
        if stream.read_buf(&mut bytes).await? == 0 {
            let cut_off = || io::Error::from(io::ErrorKind::UnexpectedEof).into();
            return if bytes.is_empty() { Ok(bytes) } else { Err(cut_off()) };
        }
        if bytes.len() > LARGEST {
            return Err(Error::Protocol("request too large".to_owned()));
        }
        ended += bytes[start..].iter().filter(|byte| **byte == 0).count();
    }
    Ok(bytes)
}
