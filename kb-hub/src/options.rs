//! Time limits and the options that exist for tests only (F-D1, F-D9, F-D10).

use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

/// Time limits of a download (F-D9) and the pauses of the automatic resume (ADR 0168).
///
/// The hub uses [`Timings::STANDARD`]. Shorter values are a test tool and can only be
/// set through [`TestOptions`]; the app never does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timings {
    /// Longest time to establish a connection (TCP and TLS).
    pub connect_timeout: Duration,
    /// Longest pause without data while waiting for a response or reading its body.
    pub read_timeout: Duration,
    /// Pauses before the first, second and third automatic resume of a download.
    pub resume_pauses: [Duration; 3],
}

impl Timings {
    /// The values the app uses: connection 30 s, read pause 60 s, resumes after 2, 8 and
    /// 30 s. There is no limit for a whole transfer.
    pub const STANDARD: Timings = Timings {
        connect_timeout: Duration::from_secs(30),
        read_timeout: Duration::from_secs(60),
        resume_pauses: [
            Duration::from_secs(2),
            Duration::from_secs(8),
            Duration::from_secs(30),
        ],
    };
}

impl Default for Timings {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// Resolves a host name for [`TestNetwork`]: the addresses to connect to, or `None` for a
/// name that is not found.
pub type TestResolver = Arc<dyn Fn(&str) -> Option<Vec<SocketAddr>> + Send + Sync>;

/// Which proxy a [`TestNetwork`] uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestProxy {
    /// No proxy, whatever the environment or Windows says. Keeps tests independent of
    /// the machine.
    None,
    /// The same as the app: `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY` of the process, else
    /// the proxy entered in Windows.
    System,
    /// This proxy for every request, for example `http://127.0.0.1:8080`.
    Url(String),
}

/// Test tool: the seam of F-D10 at which a test redirects the network to a local server.
///
/// Everything else runs as in the app: HTTPS only, redirects, `Range`, time limits, the
/// certificate check through Windows. The seam replaces only the name resolution, adds
/// root certificates to the ones Windows trusts (the check itself stays on), and fixes
/// the proxy. The app never uses it.
#[derive(Clone)]
pub struct TestNetwork {
    /// Resolves every host name instead of the system resolver.
    pub lookup: TestResolver,
    /// PEM certificates trusted in addition to the Windows certificate store.
    pub extra_root_certificates_pem: Vec<Vec<u8>>,
    /// The proxy to use.
    pub proxy: TestProxy,
}

impl fmt::Debug for TestNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestNetwork")
            .field(
                "extra_root_certificates_pem",
                &self.extra_root_certificates_pem.len(),
            )
            .field("proxy", &self.proxy)
            .finish_non_exhaustive()
    }
}

/// Test tool: a write into a partial file fails once the file would grow beyond
/// `at_byte`, with the Windows error `raw_os_error` (112 and 39 are a full disk). The
/// bytes up to `at_byte` are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteFault {
    /// Length of the partial file at which writing fails.
    pub at_byte: u64,
    /// The raw error code of the operating system for the failure (Windows 112 or 39,
    /// unix `ENOSPC` or `EDQUOT` for a full disk).
    pub raw_os_error: i32,
}

/// Test tool: options for [`LocalModelHub::with_test_options`](crate::LocalModelHub::with_test_options).
/// The app uses [`LocalModelHub::new`](crate::LocalModelHub::new), which is the same as
/// these options at their default.
#[derive(Debug, Clone, Default)]
pub struct TestOptions {
    /// Shorter time limits and pauses.
    pub timings: Timings,
    /// The network seam; `None` is the real network like in the app.
    pub network: Option<TestNetwork>,
    /// An injected write failure.
    pub write_fault: Option<WriteFault>,
    /// A call waits this long after joining the fetch of a file before it looks at its
    /// progress, like a call whose executor is busy. With it a test makes sure that a
    /// fetch ending before that first look still yields its `Copying` or `Downloading`.
    pub follow_delay: Option<Duration>,
}
