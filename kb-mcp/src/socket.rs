//! The channel of the app on unix (F-J1-mac, F-J17-mac, ADR 0300, ADR 0305): a Unix
//! domain socket in a folder that only the own user may enter, serving every connection
//! of the own user over the same `KnowledgeBase`.
//!
//! Like the named pipe on Windows, everything runs inside one future: the connections
//! are futures in a [`FuturesUnordered`], not spawned tasks.

use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::StreamExt;
use futures::future::BoxFuture;
use futures::stream::FuturesUnordered;
use kb_core::{CancellationToken, KnowledgeBase};
use tokio::net::{UnixListener, UnixStream};

use crate::connection;
use crate::diag::{Level, log};
use crate::socket_security::{check_peer_owner, current_uid};

/// Identifier of the app (`identifier` in `app/tauri.conf.json`); its data folder holds
/// the socket (ADR 0305).
pub const APP_IDENTIFIER: &str = "dev.kerker.ragoxide";

/// Size of the path field of a socket address, the closing zero byte included.
#[cfg(target_os = "macos")]
const ADDRESS_BYTES: usize = 104;
#[cfg(not(target_os = "macos"))]
const ADDRESS_BYTES: usize = 108;

/// Longest path of the socket in bytes (macOS: 103, plus the closing zero byte 104).
pub const MAX_SOCKET_PATH_BYTES: usize = ADDRESS_BYTES - 1;

/// Rights of the folder of the socket and of the socket itself (F-J17-mac).
const FOLDER_MODE: u32 = 0o700;
const SOCKET_MODE: u32 = 0o600;

/// How long the connections may take to close after the token fired (J21: within 1 s).
const CLOSE_LIMIT: Duration = Duration::from_millis(900);

/// Pause after a failed `accept` (for example too many open files), so that the loop
/// does not spin.
const ACCEPT_PAUSE: Duration = Duration::from_millis(10);

/// Path of the channel of the current user: `mcp/mcp.sock` in the data folder of the app
/// (on macOS `~/Library/Application Support/dev.kerker.ragoxide`, elsewhere
/// `$XDG_DATA_HOME/dev.kerker.ragoxide` or `~/.local/share/dev.kerker.ragoxide`).
/// Fails if the home folder is unknown.
pub fn socket_path() -> io::Result<PathBuf> {
    Ok(socket_path_in(&app_data_dir()?))
}

/// The path of the socket in the data folder `data_dir` of the app: `mcp/mcp.sock`.
pub fn socket_path_in(data_dir: &Path) -> PathBuf {
    data_dir.join("mcp").join("mcp.sock")
}

fn home_dir() -> io::Result<PathBuf> {
    std::env::home_dir()
        .filter(|home| home.is_absolute())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "the home folder of the user is unknown",
            )
        })
}

#[cfg(target_os = "macos")]
fn app_data_dir() -> io::Result<PathBuf> {
    Ok(home_dir()?
        .join("Library")
        .join("Application Support")
        .join(APP_IDENTIFIER))
}

#[cfg(not(target_os = "macos"))]
fn app_data_dir() -> io::Result<PathBuf> {
    let base = match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
        Some(base) if base.is_absolute() => base,
        _ => home_dir()?.join(".local").join("share"),
    };
    Ok(base.join(APP_IDENTIFIER))
}

fn refused(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

/// A path too long for a socket address is a clear error naming its length (F-J1-mac).
fn check_length(path: &Path) -> io::Result<()> {
    let length = path.as_os_str().len();
    if length > MAX_SOCKET_PATH_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "the path of the MCP socket is {length} bytes long, a socket address takes \
                 at most {MAX_SOCKET_PATH_BYTES} ({ADDRESS_BYTES} with the closing zero \
                 byte); a shorter user name or data folder is needed"
            ),
        ));
    }
    Ok(())
}

/// Creates the folder of the socket with `0700` or checks an existing one: a folder (not
/// a link) of the user `owner` with exactly `0700`. An existing folder with other rights
/// or another owner is a clear error; its rights are not changed (F-J17-mac).
fn prepare_folder(folder: &Path, owner: u32) -> io::Result<()> {
    if let Some(parent) = folder.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    match fs::DirBuilder::new().mode(FOLDER_MODE).create(folder) {
        // The mode of `create` passes the umask; this sets it exactly.
        Ok(()) => fs::set_permissions(folder, Permissions::from_mode(FOLDER_MODE))?,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let metadata = fs::symlink_metadata(folder)?;
    if !metadata.file_type().is_dir() {
        return Err(refused(
            "the folder of the MCP socket is no folder but a link or a file".to_owned(),
        ));
    }
    if metadata.uid() != owner {
        return Err(refused(format!(
            "the folder of the MCP socket belongs to user id {}, not to this user ({owner})",
            metadata.uid()
        )));
    }
    let mode = metadata.mode() & 0o7777;
    if mode != FOLDER_MODE {
        return Err(refused(format!(
            "the folder of the MCP socket has the rights {mode:04o}, the channel needs \
             {FOLDER_MODE:04o} and does not change them"
        )));
    }
    Ok(())
}

fn in_use() -> io::Error {
    io::Error::new(
        io::ErrorKind::AddrInUse,
        "a server answers at the path of the MCP socket already; another RagOxide or \
         another program serves it",
    )
}

/// First instance (F-J1-mac): a server that answers at `path` is a clear error; a socket
/// file nobody listens on (connecting is refused) is an orphan of an earlier run and is
/// removed. Anything else at the path is left alone and is an error.
async fn take_over(path: &Path) -> io::Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !metadata.file_type().is_socket() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "something other than a socket lies at the path of the MCP socket; the channel \
             does not remove it",
        ));
    }
    match UnixStream::connect(path).await {
        // Dropped at once, without a byte.
        Ok(_answering) => Err(in_use()),
        Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
            log(Level::Info, format_args!("orphaned socket file replaced"));
            match fs::remove_file(path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        }
        Err(error) => Err(error),
    }
}

/// The socket file of this channel; removed when the channel ends or its future is
/// dropped, but only while the path still names this very file.
struct SocketFile {
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl Drop for SocketFile {
    fn drop(&mut self) {
        if let Ok(metadata) = fs::symlink_metadata(&self.path)
            && metadata.dev() == self.device
            && metadata.ino() == self.inode
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Opens the socket at `path`: length, folder, first instance, then `0600`.
async fn open(path: &Path) -> io::Result<(UnixListener, SocketFile)> {
    check_length(path)?;
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "the path of the MCP socket names no folder",
            )
        })?;
    prepare_folder(folder, current_uid()?)?;
    take_over(path).await?;
    let listener = UnixListener::bind(path).map_err(|error| {
        if error.kind() == io::ErrorKind::AddrInUse {
            in_use()
        } else {
            error
        }
    })?;
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => {
            let _ = fs::remove_file(path);
            return Err(error);
        }
    };
    let file = SocketFile {
        path: path.to_owned(),
        device: metadata.dev(),
        inode: metadata.ino(),
    };
    // Until here the socket has the rights of the umask; the folder (0700) keeps
    // everybody else out in the meantime.
    fs::set_permissions(path, Permissions::from_mode(SOCKET_MODE))?;
    Ok((listener, file))
}

/// Serves the socket `path` until `shutdown` fires; see
/// [`crate::McpServer::serve_socket_at`].
pub(crate) async fn serve(
    kb: KnowledgeBase,
    path: &Path,
    shutdown: CancellationToken,
) -> io::Result<()> {
    let own = current_uid()?;
    serve_with(path, own, shutdown, move |stream, token| {
        let kb = kb.clone();
        Box::pin(async move {
            let (reader, writer) = stream.into_split();
            let _ = connection::serve(kb, reader, writer, token).await;
            log(Level::Info, format_args!("socket connection closed"));
        })
    })
    .await
}

/// The loop of the channel: accepts connections of processes of the user `peer_uid`
/// and hands each to `handle`; others are closed without a byte read or written.
async fn serve_with<F>(
    path: &Path,
    peer_uid: u32,
    shutdown: CancellationToken,
    mut handle: F,
) -> io::Result<()>
where
    F: FnMut(UnixStream, CancellationToken) -> BoxFuture<'static, ()>,
{
    let (listener, file) = open(path).await?;
    let channel = shutdown.child_token();
    let mut connections: FuturesUnordered<BoxFuture<'static, ()>> = FuturesUnordered::new();
    loop {
        tokio::select! {
            () = shutdown.cancelled() => break,
            Some(()) = connections.next(), if !connections.is_empty() => {}
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => match check_peer_owner(&stream, peer_uid) {
                    Ok(()) => {
                        log(Level::Info, format_args!("socket connection opened"));
                        connections.push(handle(stream, channel.child_token()));
                    }
                    Err(error) => {
                        // Dropping the stream closes it before anything was read.
                        log(
                            Level::Error,
                            format_args!(
                                "socket connection refused, its process belongs to another \
                                 user: {:?}",
                                error.kind()
                            ),
                        );
                    }
                },
                Err(error) => {
                    log(Level::Info, format_args!("socket accept failed: {:?}", error.kind()));
                    tokio::time::sleep(ACCEPT_PAUSE).await;
                }
            }
        }
    }
    // No new connections, and the path is free for the next start.
    drop(listener);
    drop(file);
    channel.cancel();
    let closing = async { while connections.next().await.is_some() {} };
    if tokio::time::timeout(CLOSE_LIMIT, closing).await.is_err() {
        log(
            Level::Info,
            format_args!("socket connections dropped after the close limit"),
        );
    }
    // Dropping the rest drops their requests and answer streams (F-J8).
    drop(connections);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// A short folder of its own under the temporary folder, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "rx-{tag}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::SeqCst)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A channel that expects peers of `peer_uid`; counts the connections it serves and
    /// the bytes it reads from them.
    async fn foreign_peer_check(peer_uid: u32) -> (usize, usize, Vec<u8>) {
        let scratch = Scratch::new("peer");
        let path = socket_path_in(&scratch.0);
        let served = Arc::new(AtomicUsize::new(0));
        let read = Arc::new(AtomicUsize::new(0));
        let shutdown = CancellationToken::new();
        let task = {
            let (path, shutdown) = (path.clone(), shutdown.clone());
            let (served, read) = (Arc::clone(&served), Arc::clone(&read));
            tokio::spawn(async move {
                serve_with(&path, peer_uid, shutdown, move |mut stream, _| {
                    served.fetch_add(1, Ordering::SeqCst);
                    let read = Arc::clone(&read);
                    Box::pin(async move {
                        let mut buffer = [0u8; 64];
                        let n = stream.read(&mut buffer).await.unwrap_or(0);
                        read.fetch_add(n, Ordering::SeqCst);
                        let _ = stream.write_all(b"hello\n").await;
                    })
                })
                .await
            })
        };
        let started = std::time::Instant::now();
        let mut client = loop {
            match UnixStream::connect(&path).await {
                Ok(client) => break client,
                Err(_) if started.elapsed() < Duration::from_secs(5) => {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                Err(error) => panic!("the channel did not open: {error}"),
            }
        };
        let _ = client.write_all(b"{\"jsonrpc\":\"2.0\"}\n").await;
        let mut received = Vec::new();
        let _ =
            tokio::time::timeout(Duration::from_secs(5), client.read_to_end(&mut received)).await;
        shutdown.cancel();
        task.await.unwrap().unwrap();
        (
            served.load(Ordering::SeqCst),
            read.load(Ordering::SeqCst),
            received,
        )
    }

    #[tokio::test]
    async fn j21_mac_channel_refuses_a_process_of_another_user() {
        let own = current_uid().unwrap();
        // Peers of the own user are served (counter-check of the test itself).
        let (served, read, received) = foreign_peer_check(own).await;
        assert_eq!((served, received.as_slice()), (1, &b"hello\n"[..]));
        assert!(read > 0);
        // A peer of another user (simulated: the channel expects another id) is closed
        // without a byte read or written.
        for foreign in [0, 4_242_424] {
            if foreign == own {
                continue;
            }
            let (served, read, received) = foreign_peer_check(foreign).await;
            assert_eq!(served, 0, "uid {foreign}");
            assert_eq!(read, 0, "uid {foreign}");
            assert!(received.is_empty(), "uid {foreign}: {received:?}");
        }
    }
}
