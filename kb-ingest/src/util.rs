//! Small helpers: racing against the cancel token, moving blocking work off the async
//! executor, and passing errors between runs.

use std::future::Future;
use std::io;

use futures::future::{Either, select};
use kb_core::{CancellationToken, Error, ErrorKind, Result};

/// Runs `work` until it ends or `cancel` is cancelled, whichever comes first (F12): a
/// component that ignores the token is dropped at the cancel.
pub(crate) async fn race<T>(
    cancel: &CancellationToken,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let cancelled = cancel.cancelled();
    futures::pin_mut!(work, cancelled);
    match select(work, cancelled).await {
        Either::Left((result, _)) => result,
        Either::Right(_) => Err(Error::Cancelled),
    }
}

/// Runs blocking file system work on Tokio's blocking thread pool (inline if there is
/// no Tokio runtime) and races it against `cancel`. The work itself must check `cancel`
/// so that it ends soon after a cancel or after the caller is dropped.
pub(crate) async fn blocking<T, F>(cancel: &CancellationToken, work: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            let task = handle.spawn_blocking(work);
            race(cancel, async {
                task.await
                    .map_err(|e| Error::Io(io::Error::other(format!("file access failed: {e}"))))?
            })
            .await
        }
        Err(_) => work(),
    }
}

/// The category of `error` and its text without the prefix of the variant.
pub(crate) fn split(error: &Error) -> (ErrorKind, String) {
    let text = match error {
        Error::Cancelled => String::new(),
        Error::NotFound(m)
        | Error::UnsupportedFormat(m)
        | Error::InvalidInput(m)
        | Error::Parse(m)
        | Error::Chunk(m)
        | Error::Model(m)
        | Error::EmbeddingMismatch(m)
        | Error::Index(m)
        | Error::Network(m)
        | Error::StorageFull(m)
        | Error::ChecksumMismatch(m)
        | Error::ModelMissing(m)
        | Error::Generator(m)
        | Error::Store(m)
        | Error::ResourceBusy(m)
        | Error::Config(m) => m.clone(),
        Error::Io(e) => e.to_string(),
    };
    (error.kind(), text)
}

/// The error of category `kind` with the text `message`, the inverse of [`split`].
pub(crate) fn join(kind: ErrorKind, message: String) -> Error {
    match kind {
        ErrorKind::Cancelled => Error::Cancelled,
        ErrorKind::NotFound => Error::NotFound(message),
        ErrorKind::UnsupportedFormat => Error::UnsupportedFormat(message),
        ErrorKind::InvalidInput => Error::InvalidInput(message),
        ErrorKind::Parse => Error::Parse(message),
        ErrorKind::Chunk => Error::Chunk(message),
        ErrorKind::Model => Error::Model(message),
        ErrorKind::EmbeddingMismatch => Error::EmbeddingMismatch(message),
        ErrorKind::Index => Error::Index(message),
        ErrorKind::Network => Error::Network(message),
        ErrorKind::StorageFull => Error::StorageFull(message),
        ErrorKind::ChecksumMismatch => Error::ChecksumMismatch(message),
        ErrorKind::ModelMissing => Error::ModelMissing(message),
        ErrorKind::Generator => Error::Generator(message),
        ErrorKind::Store => Error::Store(message),
        ErrorKind::ResourceBusy => Error::ResourceBusy(message),
        ErrorKind::Config => Error::Config(message),
        ErrorKind::Io => Error::Io(io::Error::other(message)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_join_keep_kind_and_text() {
        for error in [
            Error::Store("disk".into()),
            Error::Index("broken".into()),
            Error::StorageFull("full".into()),
            Error::InvalidInput("bad".into()),
            Error::ResourceBusy("held".into()),
        ] {
            let (kind, text) = split(&error);
            let again = join(kind, text);
            assert_eq!(again.kind(), error.kind());
            assert_eq!(again.to_string(), error.to_string());
        }
        assert!(matches!(
            join(ErrorKind::Cancelled, String::new()),
            Error::Cancelled
        ));
    }
}
