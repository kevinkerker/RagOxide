//! Who is at the other end of the MCP socket (F-J17-mac, ADR 0207, ADR 0300).
//!
//! Both sides of the channel check the user id of their peer before the first byte: the
//! channel of the app for every accepted connection, the program `ragoxide-mcp` for the
//! server it connected to. Both go through `peer_cred` of [`tokio::net::UnixStream`], a
//! safe interface of `tokio`; this module calls no operating system function itself.
//! Errors come as [`std::io::Error`], never as a panic.

use std::io;

use tokio::net::UnixStream;

/// The user id this process runs as.
///
/// Read over a connected socket pair: the peer of one end is this very process. Needs a
/// running `tokio` runtime with IO enabled, like every function of the channel; without
/// a runtime it fails with an error instead of a panic.
pub fn current_uid() -> io::Result<u32> {
    if tokio::runtime::Handle::try_current().is_err() {
        return Err(io::Error::other(
            "reading the own user id needs a running tokio runtime",
        ));
    }
    let (one, _other) = UnixStream::pair()?;
    Ok(one.peer_cred()?.uid())
}

/// Checks that the process at the other end of `stream` runs as the user `expected_uid`;
/// otherwise a [`io::ErrorKind::PermissionDenied`] error. Reads and writes nothing on
/// the stream. The expected id is a parameter, so that a test can check the refusal
/// with a foreign id (J21-mac).
pub fn check_peer_owner(stream: &UnixStream, expected_uid: u32) -> io::Result<()> {
    let uid = stream.peer_cred()?.uid();
    if uid == expected_uid {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "the process at the other end of the MCP socket runs as user id {uid}, \
                 expected {expected_uid}"
            ),
        ))
    }
}
