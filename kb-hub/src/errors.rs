//! Mapping of failures onto the categories of the contract (F-D7).

use std::io;

use kb_core::{Error, ErrorKind};

/// Windows: `ERROR_DISK_FULL`.
const ERROR_DISK_FULL: i32 = 112;
/// Windows: `ERROR_HANDLE_DISK_FULL`.
const ERROR_HANDLE_DISK_FULL: i32 = 39;
/// Windows: `ERROR_SHARING_VIOLATION`.
pub(crate) const ERROR_SHARING_VIOLATION: i32 = 32;
/// Windows: `ERROR_LOCK_VIOLATION`.
pub(crate) const ERROR_LOCK_VIOLATION: i32 = 33;
/// Windows: `ERROR_ACCESS_DENIED`, also reported for a file pending deletion.
pub(crate) const ERROR_ACCESS_DENIED: i32 = 5;

/// Whether `error` means that the disk (or the quota of the user) is full. On unix these
/// are `ENOSPC` and `EDQUOT`, which the standard library reports as `StorageFull` and
/// `QuotaExceeded` (F-D7-mac). The raw codes are those of Windows; elsewhere they mean
/// other errors (39 is `ENOTEMPTY` on Linux, `EDESTADDRREQ` on macOS).
pub(crate) fn is_disk_full(error: &io::Error) -> bool {
    (cfg!(windows)
        && matches!(
            error.raw_os_error(),
            Some(ERROR_DISK_FULL | ERROR_HANDLE_DISK_FULL)
        ))
        || matches!(
            error.kind(),
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
        )
}

/// Whether another handle holds the file (another program, a scanner, a second
/// process). Reported as `ResourceBusy` (ADR 0287). On Windows a sharing or lock
/// violation; no raw code counts elsewhere, because the same numbers mean other errors
/// there (32 is `EPIPE` on unix). Elsewhere the lock of the partial file held by another
/// handle (`WouldBlock`, F-D16-mac); writing, renaming or deleting a regular file never
/// reports it.
pub(crate) fn is_held(error: &io::Error) -> bool {
    if cfg!(windows) {
        matches!(
            error.raw_os_error(),
            Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)
        )
    } else {
        error.kind() == io::ErrorKind::WouldBlock
    }
}

/// Whether an operation on the file is worth retrying: it is held ([`is_held`]), or
/// access is denied, which Windows also reports for a file pending deletion. Denied
/// access that remains after the retries stays `Io` (ADR 0287).
pub(crate) fn is_in_use(error: &io::Error) -> bool {
    is_held(error) || (cfg!(windows) && error.raw_os_error() == Some(ERROR_ACCESS_DENIED))
}

/// A failed read or write about `what`: `StorageFull` for a full disk, `ResourceBusy`
/// for a file another handle holds ([`is_held`]), else `Io`; `what` is in the message.
pub(crate) fn io_error(what: &str, error: io::Error) -> Error {
    if is_disk_full(&error) {
        Error::StorageFull(format!("{what}: {error}"))
    } else if is_held(&error) {
        Error::ResourceBusy(format!("{what}: {error}"))
    } else {
        Error::Io(io::Error::new(error.kind(), format!("{what}: {error}")))
    }
}

/// An error that several calls waiting for the same file receive (`Error` is not
/// `Clone`).
#[derive(Debug, Clone)]
pub(crate) struct SharedError {
    kind: ErrorKind,
    message: String,
    io_kind: io::ErrorKind,
}

impl From<Error> for SharedError {
    fn from(error: Error) -> Self {
        let io_kind = match &error {
            Error::Io(e) => e.kind(),
            _ => io::ErrorKind::Other,
        };
        let message = match &error {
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
        Self {
            kind: error.kind(),
            message,
            io_kind,
        }
    }
}

impl From<SharedError> for Error {
    fn from(shared: SharedError) -> Self {
        let m = shared.message;
        match shared.kind {
            ErrorKind::Cancelled => Error::Cancelled,
            ErrorKind::NotFound => Error::NotFound(m),
            ErrorKind::UnsupportedFormat => Error::UnsupportedFormat(m),
            ErrorKind::InvalidInput => Error::InvalidInput(m),
            ErrorKind::Parse => Error::Parse(m),
            ErrorKind::Chunk => Error::Chunk(m),
            ErrorKind::Model => Error::Model(m),
            ErrorKind::EmbeddingMismatch => Error::EmbeddingMismatch(m),
            ErrorKind::Index => Error::Index(m),
            ErrorKind::Network => Error::Network(m),
            ErrorKind::StorageFull => Error::StorageFull(m),
            ErrorKind::ChecksumMismatch => Error::ChecksumMismatch(m),
            ErrorKind::ModelMissing => Error::ModelMissing(m),
            ErrorKind::Generator => Error::Generator(m),
            ErrorKind::Store => Error::Store(m),
            ErrorKind::ResourceBusy => Error::ResourceBusy(m),
            ErrorKind::Config => Error::Config(m),
            ErrorKind::Io => Error::Io(io::Error::new(shared.io_kind, m)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn only_sharing_and_lock_violations_are_resource_busy() {
        // ADR 0287: held by someone else is `ResourceBusy`, missing rights stay `Io`.
        for code in [ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION] {
            let error = io_error("m: f", io::Error::from_raw_os_error(code));
            assert_eq!(error.kind(), ErrorKind::ResourceBusy, "{code}");
            assert!(
                error.to_string().starts_with("resource busy: m: f: "),
                "{error}"
            );
        }
        let denied = io::Error::from_raw_os_error(ERROR_ACCESS_DENIED);
        assert!(is_in_use(&denied), "still retried");
        assert_eq!(io_error("m: f", denied).kind(), ErrorKind::Io);
    }

    #[cfg(not(windows))]
    #[test]
    fn raw_windows_codes_mean_nothing_elsewhere() {
        // 32 is EPIPE, 33 EDOM and 5 EIO on unix: plain `Io`, not retried.
        for code in [
            ERROR_SHARING_VIOLATION,
            ERROR_LOCK_VIOLATION,
            ERROR_ACCESS_DENIED,
        ] {
            let error = io::Error::from_raw_os_error(code);
            assert!(!is_in_use(&error), "{code}");
            assert_eq!(io_error("m: f", error).kind(), ErrorKind::Io, "{code}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_full_disk_on_windows_is_storage_full() {
        for code in [ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL] {
            let error = io_error("m: f", io::Error::from_raw_os_error(code));
            assert_eq!(error.kind(), ErrorKind::StorageFull, "{code}");
        }
    }

    /// `ENOSPC` and `EDQUOT` of the platform.
    #[cfg(target_os = "macos")]
    const UNIX_FULL: [i32; 2] = [28, 69];
    #[cfg(all(unix, not(target_os = "macos")))]
    const UNIX_FULL: [i32; 2] = [28, 122];

    #[cfg(unix)]
    #[test]
    fn enospc_and_edquot_are_storage_full_and_windows_codes_are_not() {
        // F-D7-mac.
        for code in UNIX_FULL {
            let error = io_error("m: f", io::Error::from_raw_os_error(code));
            assert_eq!(error.kind(), ErrorKind::StorageFull, "{code}");
            assert!(error.to_string().contains("m: f: "), "{error}");
        }
        // 112 and 39 of Windows are other errors here (39: ENOTEMPTY on Linux).
        for code in [ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL] {
            let error = io_error("m: f", io::Error::from_raw_os_error(code));
            assert_eq!(error.kind(), ErrorKind::Io, "{code}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_held_lock_is_resource_busy_and_retried_elsewhere() {
        // F-D16-mac: the lock of another handle, as `open_exclusive` reports it.
        let held = io::Error::from(io::ErrorKind::WouldBlock);
        assert!(is_held(&held));
        assert!(is_in_use(&held));
        assert_eq!(io_error("m: f", held).kind(), ErrorKind::ResourceBusy);
        // Missing rights stay `Io` and are not retried (ADR 0287).
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        assert!(!is_in_use(&denied));
        assert_eq!(io_error("m: f", denied).kind(), ErrorKind::Io);
    }

    #[test]
    fn resource_busy_survives_sharing_between_calls() {
        let shared = SharedError::from(Error::ResourceBusy("m: f held".into()));
        let back = Error::from(shared);
        assert_eq!(back.kind(), ErrorKind::ResourceBusy);
        assert_eq!(back.to_string(), "resource busy: m: f held");
    }
}
