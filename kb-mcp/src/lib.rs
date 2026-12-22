//! The knowledge base as an MCP server (package J, ADR 0004, ADR 0206 to ADR 0216).
//!
//! [`McpServer`] serves the tools `search`, `ask`, `get_document` and `list_documents`
//! and the documents as resources over any byte connection, over stdio and over the
//! channel of the app that only the own user may open: a named pipe on Windows, a Unix
//! domain socket elsewhere (F-J1-mac, ADR 0305). The
//! program `ragoxide-mcp` connects an MCP client on stdio with that channel
//! ([`run_bridge`]). Everything only reads: the server calls `search`, `ask` without
//! chat, `documents`, `document`, `document_content` and the settings of the
//! [`KnowledgeBase`], nothing else.
//!
//! Lines are newline-delimited JSON-RPC 2.0 in both protocol versions `2025-11-25` and
//! `2026-07-28`. Diagnostics go to stderr only, switched on by [`LOG_VARIABLE`]. No
//! function opens a network connection or starts a runtime of its own.

mod bridge;
mod catalog;
mod connection;
mod diag;
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
pub mod pipe_security;
mod protocol;
mod render;
#[cfg(unix)]
mod socket;
#[cfg(unix)]
pub mod socket_security;
mod tools;

use std::io;

use kb_core::{CancellationToken, KnowledgeBase};
#[cfg(windows)]
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncWrite};

pub use bridge::{BridgeOptions, run_bridge};
pub use catalog::{resource_template, tools};
pub use diag::LOG_VARIABLE;
pub use protocol::{LEGACY_VERSION, MAX_LINE_BYTES, MODERN_VERSION, SERVER_NAME, SERVER_VERSION};
pub use render::{document_uri, location, parse_document_uri};
#[cfg(unix)]
pub use socket::{APP_IDENTIFIER, MAX_SOCKET_PATH_BYTES, socket_path, socket_path_in};
pub use tools::UNAVAILABLE_MESSAGE;

/// The MCP server over one [`KnowledgeBase`] (F-J1). Clones of the knowledge base share
/// the answerer and its queue, so every connection of one server, and the app itself,
/// wait in the same queue (ADR 0062).
#[derive(Clone)]
pub struct McpServer {
    kb: KnowledgeBase,
}

impl McpServer {
    /// A server over `kb`.
    pub fn new(kb: KnowledgeBase) -> Self {
        Self { kb }
    }

    /// Serves one connection until the peer ends it or a read or write fails. When it
    /// ends, every running request of the connection is cancelled and its answer stream
    /// dropped (F-J8). Several connections may run at the same time. A write that fails
    /// because the client closed the connection is a normal end and returns `Ok`
    /// (ADR 0292).
    pub async fn serve_connection<R, W>(&self, reader: R, writer: W) -> io::Result<()>
    where
        R: AsyncRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        connection::serve(self.kb.clone(), reader, writer, CancellationToken::new())
            .await
            .map(|_| ())
    }

    /// Serves stdin and stdout of the process until stdin ends (for the example server
    /// and tests; the app uses the channel). If the client closes the connection while
    /// answers are still due, this writes one line without content to stderr and
    /// returns `Ok` (F-J8, ADR 0292).
    pub async fn serve_stdio(&self) -> io::Result<()> {
        let ending = connection::serve(
            self.kb.clone(),
            tokio::io::stdin(),
            tokio::io::stdout(),
            CancellationToken::new(),
        )
        .await?;
        if ending == connection::Ending::ClientGone {
            diag::client_gone_notice();
        }
        Ok(())
    }

    /// The channel of the app (ADR 0206): opens the named pipe [`pipe_name`] as its first
    /// instance with the rights of F-J17, rejects remote clients and serves every
    /// connection over this server until `shutdown` fires. Fails at once if a pipe of
    /// that name exists already. After `shutdown`, running requests are cancelled and
    /// all connections are closed within one second.
    #[cfg(windows)]
    pub async fn serve_pipe(&self, shutdown: CancellationToken) -> io::Result<()> {
        self.serve_pipe_named(&pipe_name(), shutdown).await
    }

    /// [`McpServer::serve_pipe`] under another full pipe name (`\\.\pipe\…`), for tests.
    #[cfg(windows)]
    pub async fn serve_pipe_named(
        &self,
        name: &str,
        shutdown: CancellationToken,
    ) -> io::Result<()> {
        pipe::serve(self.kb.clone(), name, shutdown).await
    }

    /// The channel of the app on unix (F-J1-mac, ADR 0305): opens the Unix domain socket
    /// [`socket_path`] in a folder with the rights `0700` and the socket with `0600`
    /// (F-J17-mac), serves every connection of a process of the own user over this
    /// server and closes others without a byte, until `shutdown` fires. Fails at once if
    /// the path is longer than [`MAX_SOCKET_PATH_BYTES`], if an existing folder has other
    /// rights or another owner, or if a server answers at the path already; a socket
    /// file nobody listens on is replaced. After `shutdown`, running requests are
    /// cancelled, all connections are closed within one second and the socket file is
    /// removed. Needs a `tokio` runtime with IO enabled.
    #[cfg(unix)]
    pub async fn serve_socket(&self, shutdown: CancellationToken) -> io::Result<()> {
        self.serve_socket_at(&socket_path()?, shutdown).await
    }

    /// [`McpServer::serve_socket`] at another path, for tests and for an app with
    /// another data folder ([`socket_path_in`]).
    #[cfg(unix)]
    pub async fn serve_socket_at(
        &self,
        path: &std::path::Path,
        shutdown: CancellationToken,
    ) -> io::Result<()> {
        socket::serve(self.kb.clone(), path, shutdown).await
    }
}

/// Full name of the channel of the current user: `\\.\pipe\ragoxide-mcp-` and the first
/// 16 hex digits of the SHA-256 of the user name (F-J1). Windows only; on unix the
/// channel is [`socket_path`].
#[cfg(windows)]
pub fn pipe_name() -> String {
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    pipe_name_for(&user)
}

/// [`pipe_name`] for the user name `user`.
#[cfg(windows)]
pub fn pipe_name_for(user: &str) -> String {
    let digest = Sha256::digest(user.as_bytes());
    let hex: String = digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!(r"\\.\pipe\ragoxide-mcp-{hex}")
}
