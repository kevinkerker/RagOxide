//! The channel of the app (ADR 0206, F-J1): a Windows named pipe that only the own user
//! may open, serving every connection over the same `KnowledgeBase`.
//!
//! Like a single connection, everything runs inside one future: the connections are
//! futures in a [`FuturesUnordered`], not spawned tasks.

use std::io;
use std::time::Duration;

use futures::StreamExt;
use futures::future::BoxFuture;
use futures::stream::FuturesUnordered;
use kb_core::{CancellationToken, KnowledgeBase};
use tokio::net::windows::named_pipe::NamedPipeServer;

use crate::connection;
use crate::diag::{Level, log};
use crate::pipe_security::create_pipe_instance;

/// How long the connections may take to close after the token fired (J21: within 1 s).
const CLOSE_LIMIT: Duration = Duration::from_millis(900);

/// Windows error of `CreateNamedPipeW` when "first instance" is asked for and a pipe of
/// that name exists.
const ERROR_ACCESS_DENIED: i32 = 5;

/// Creates the first instance; a pipe of this name that exists already is a clear error.
fn first_instance(name: &str) -> io::Result<NamedPipeServer> {
    create_pipe_instance(name, true).map_err(|error| {
        if error.raw_os_error() == Some(ERROR_ACCESS_DENIED) {
            io::Error::new(
                io::ErrorKind::AddrInUse,
                "a pipe with the name of the MCP channel exists already; another RagOxide or \
                 another program serves it",
            )
        } else {
            error
        }
    })
}

/// Serves the pipe `name` (full name `\\.\pipe\…`) until `shutdown` fires; see
/// [`crate::McpServer::serve_pipe_named`].
pub(crate) async fn serve(
    kb: KnowledgeBase,
    name: &str,
    shutdown: CancellationToken,
) -> io::Result<()> {
    let mut listening = first_instance(name)?;
    let channel = shutdown.child_token();
    let mut connections: FuturesUnordered<BoxFuture<'static, ()>> = FuturesUnordered::new();
    loop {
        tokio::select! {
            () = shutdown.cancelled() => break,
            Some(()) = connections.next(), if !connections.is_empty() => {}
            connected = listening.connect() => {
                // The next instance exists before this one is served, so that clients
                // never find the pipe missing while the app runs.
                let next = create_pipe_instance(name, false)?;
                let pipe = std::mem::replace(&mut listening, next);
                match connected {
                    Ok(()) => {
                        log(Level::Info, format_args!("pipe connection opened"));
                        let (reader, writer) = tokio::io::split(pipe);
                        let kb = kb.clone();
                        let token = channel.child_token();
                        connections.push(Box::pin(async move {
                            let _ = connection::serve(kb, reader, writer, token).await;
                            log(Level::Info, format_args!("pipe connection closed"));
                        }));
                    }
                    Err(error) => {
                        log(Level::Info, format_args!("pipe connect failed: {:?}", error.kind()));
                    }
                }
            }
        }
    }
    drop(listening);
    channel.cancel();
    let closing = async { while connections.next().await.is_some() {} };
    if tokio::time::timeout(CLOSE_LIMIT, closing).await.is_err() {
        log(
            Level::Info,
            format_args!("pipe connections dropped after the close limit"),
        );
    }
    // Dropping the rest drops their requests and answer streams (F-J8).
    drop(connections);
    Ok(())
}
