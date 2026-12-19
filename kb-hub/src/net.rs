//! HTTP client and the download of one file (F-D7, F-D9, ADR 0166, ADR 0168).

use std::error::Error as StdError;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use kb_core::{Error, Result};
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::{Client, StatusCode, redirect};
use tokio_util::sync::CancellationToken;

use crate::files::{CHUNK, PartFile};
use crate::options::{TestNetwork, TestProxy, TestResolver, Timings};

/// Most redirects followed for one request (the hosts in use need one or two).
const MAX_REDIRECTS: usize = 10;

/// Received bytes are written at the latest after this time, so a slow transfer still
/// reports progress every second (F-D13).
const FLUSH_EVERY: Duration = Duration::from_millis(250);

/// Builds the client. Certificates are checked through Windows (rustls with the platform
/// verifier), the proxy comes from `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY` and else
/// from the Windows settings; all of this is the default of `reqwest` (ADR 0166). There
/// is a limit for connecting and for every read, none for a whole transfer (F-D9).
pub(crate) fn client(timings: &Timings, test: Option<&TestNetwork>) -> Result<Client> {
    let policy = redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > MAX_REDIRECTS {
            attempt.error("more than 10 redirects")
        } else if attempt.url().scheme() != "https" {
            attempt.error("redirect to an address without https")
        } else {
            attempt.follow()
        }
    });
    let mut builder = Client::builder()
        .https_only(true)
        .redirect(policy)
        .connect_timeout(timings.connect_timeout)
        .read_timeout(timings.read_timeout)
        .tls_backend_rustls();
    if let Some(test) = test {
        builder = builder.dns_resolver(Arc::new(SeamResolver(Arc::clone(&test.lookup))));
        let mut certificates = Vec::new();
        for pem in &test.extra_root_certificates_pem {
            certificates.push(
                reqwest::Certificate::from_pem(pem)
                    .map_err(|e| Error::InvalidInput(format!("test certificate: {e}")))?,
            );
        }
        builder = builder.tls_certs_merge(certificates);
        builder = match &test.proxy {
            TestProxy::None => builder.no_proxy(),
            TestProxy::System => builder,
            TestProxy::Url(url) => builder.proxy(
                reqwest::Proxy::all(url)
                    .map_err(|e| Error::InvalidInput(format!("test proxy: {e}")))?,
            ),
        };
    }
    builder
        .build()
        .map_err(|e| Error::Network(format!("HTTP client: {}", chain(&e))))
}

/// The name resolution of the test seam (F-D10).
struct SeamResolver(TestResolver);

// The method name is given by the trait of `reqwest`.
impl reqwest::dns::Resolve for SeamResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let found = (self.0)(name.as_str());
        let host = name.as_str().to_owned();
        Box::pin(async move {
            match found {
                Some(addrs) if !addrs.is_empty() => {
                    let addrs: Box<dyn Iterator<Item = SocketAddr> + Send> =
                        Box::new(addrs.into_iter());
                    Ok(addrs)
                }
                _ => Err(Box::new(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("host {host} not found"),
                )) as Box<dyn StdError + Send + Sync>),
            }
        })
    }
}

/// `error` and all its causes. An `io::Error` hides the error it wraps from `source()`;
/// it is visited through `get_ref()`.
fn causes<'a>(error: &'a (dyn StdError + 'static)) -> Vec<&'a (dyn StdError + 'static)> {
    let mut out = Vec::new();
    let mut stack = vec![error];
    while let Some(e) = stack.pop() {
        if out.len() > 32 {
            break;
        }
        out.push(e);
        if let Some(source) = e.source() {
            stack.push(source);
        }
        if let Some(inner) = e.downcast_ref::<io::Error>().and_then(|io| io.get_ref()) {
            stack.push(inner);
        }
    }
    out
}

/// The text of an error and its causes, without any address (signed CDN addresses carry
/// tokens) and without file contents.
fn chain(error: &(dyn StdError + 'static)) -> String {
    let mut parts: Vec<String> = Vec::new();
    for e in causes(error) {
        let text = e.to_string();
        if !parts.iter().any(|p| p.contains(&text)) {
            parts.push(text);
        }
    }
    parts.join(": ")
}

/// Whether the chain of `error` holds a failed TLS handshake or certificate check.
fn is_tls(error: &(dyn StdError + 'static)) -> bool {
    causes(error)
        .iter()
        .any(|e| e.downcast_ref::<rustls::Error>().is_some())
}

/// Whether the chain of `error` holds a failure of the proxy tunnel (`hyper-util` names
/// these "tunnel error").
fn is_proxy(error: &(dyn StdError + 'static)) -> bool {
    causes(error)
        .iter()
        .any(|e| e.to_string().starts_with("tunnel error"))
}

/// Outcome of one request.
enum Failure {
    /// A failure after which the download resumes by itself (ADR 0168): refused
    /// connection, name resolution, broken connection, time limit, HTTP 5xx and 429.
    Transient(String),
    /// A failure that ends the download at once.
    Final(Error),
}

/// What a failed request is, from the error of `reqwest`.
fn classify(error: reqwest::Error, what: &str) -> Failure {
    let error = error.without_url();
    let text = chain(&error);
    if is_tls(&error) {
        Failure::Final(Error::Network(format!("{what}: TLS: {text}")))
    } else if is_proxy(&error) {
        Failure::Final(Error::Network(format!("{what}: proxy: {text}")))
    } else if error.is_redirect() || error.is_builder() {
        Failure::Final(Error::Network(format!("{what}: {text}")))
    } else {
        Failure::Transient(format!("{what}: {text}"))
    }
}

/// Where a download reports its state.
pub(crate) trait Progress: Send + Sync {
    /// Bytes on disk now; `restart` is true when the file starts over at 0.
    fn report(&self, done: u64, total: Option<u64>, restart: bool);
}

/// Everything a download needs besides the partial file.
pub(crate) struct Download<'a> {
    pub client: &'a Client,
    pub timings: Timings,
    pub url: &'a str,
    pub label: &'a str,
    pub size_bytes: Option<u64>,
    pub cancel: &'a CancellationToken,
    pub progress: &'a dyn Progress,
}

/// Result of one request.
enum Step {
    /// The body was read to its end.
    Complete,
    /// The server says the range starts at or after the end (416): the partial file may
    /// already be complete.
    PastEnd,
}

impl Download<'_> {
    /// The host of the address, for messages (F-D7).
    fn host(&self) -> String {
        reqwest::Url::parse(self.url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_else(|| "?".to_owned())
    }

    /// Downloads the rest of the file into `part`, resuming by itself up to three times
    /// (ADR 0168). Returns the partial file when the body was read completely; the
    /// caller checks the checksum. `past_end` tells whether the server reported the
    /// partial file as already complete.
    pub async fn run(&self, part: PartFile) -> (Option<PartFile>, Result<bool>) {
        let what = format!("{} from {}", self.label, self.host());
        let mut part = Some(part);
        let mut resumes = 0;
        let mut requests = 0;
        loop {
            if self.cancel.is_cancelled() {
                return (part, Err(Error::Cancelled));
            }
            requests += 1;
            let (back, step) = self.request(part.take(), &what).await;
            part = back;
            match step {
                Ok(Step::Complete) => return (part, Ok(false)),
                Ok(Step::PastEnd) => return (part, Ok(true)),
                Err(Failure::Final(error)) => return (part, Err(error)),
                Err(Failure::Transient(text)) => {
                    if resumes == self.timings.resume_pauses.len() {
                        return (
                            part,
                            Err(Error::Network(format!(
                                "{text} (after {requests} requests)"
                            ))),
                        );
                    }
                    let pause = self.timings.resume_pauses[resumes];
                    resumes += 1;
                    tokio::select! {
                        biased;
                        () = self.cancel.cancelled() => return (part, Err(Error::Cancelled)),
                        () = tokio::time::sleep(pause) => {}
                    }
                }
            }
        }
    }

    /// One request from the current length of the partial file on.
    async fn request(
        &self,
        part: Option<PartFile>,
        what: &str,
    ) -> (Option<PartFile>, std::result::Result<Step, Failure>) {
        let Some(mut part) = part else {
            return (
                None,
                Err(Failure::Final(Error::Io(io::Error::other(format!(
                    "{what}: partial file lost"
                ))))),
            );
        };
        let start = part.len();
        self.progress.report(start, self.size_bytes, false);
        let mut request = self.client.get(self.url);
        if start > 0 {
            request = request.header(RANGE, format!("bytes={start}-"));
        }
        let response = tokio::select! {
            biased;
            () = self.cancel.cancelled() => return (Some(part), Err(Failure::Final(Error::Cancelled))),
            response = request.send() => response,
        };
        let mut response = match response {
            Ok(response) => response,
            Err(error) => return (Some(part), Err(classify(error, what))),
        };
        let status = response.status();
        let announced: Option<u64>;
        let mut total = self.size_bytes;
        let mut range_size = None;
        match status {
            StatusCode::PARTIAL_CONTENT => {
                let range = response
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(parse_content_range);
                match range {
                    Some((first, last, size)) if first == start && last >= first => {
                        announced = Some(last - first + 1);
                        if size.is_some() {
                            total = size;
                            range_size = size;
                        }
                    }
                    _ => {
                        return (
                            Some(part),
                            Err(Failure::Final(Error::Network(format!(
                                "{what}: HTTP 206 with a Content-Range that does not continue at byte {start}"
                            )))),
                        );
                    }
                }
            }
            StatusCode::OK => {
                announced = response.content_length();
                if announced.is_some() {
                    total = announced;
                }
                if start > 0 {
                    // The server ignored the range: start over, without double bytes.
                    let (back, result) =
                        blocking(part, |p| p.restart().map_err(|e| p.error(e))).await;
                    part = match back {
                        Some(p) => p,
                        None => return (None, Err(Failure::Final(lost(what)))),
                    };
                    if let Err(error) = result {
                        return (Some(part), Err(Failure::Final(error)));
                    }
                    self.progress.report(0, total, true);
                }
            }
            StatusCode::RANGE_NOT_SATISFIABLE if start > 0 => {
                return (Some(part), Ok(Step::PastEnd));
            }
            StatusCode::NOT_FOUND | StatusCode::GONE => {
                return (
                    Some(part),
                    Err(Failure::Final(Error::Model(format!(
                        "{what}: HTTP {status}: the source does not have the file; models.toml is wrong"
                    )))),
                );
            }
            s if s == StatusCode::TOO_MANY_REQUESTS || s.is_server_error() => {
                return (
                    Some(part),
                    Err(Failure::Transient(format!("{what}: HTTP {status}"))),
                );
            }
            _ => {
                return (
                    Some(part),
                    Err(Failure::Final(Error::Network(format!(
                        "{what}: HTTP {status}"
                    )))),
                );
            }
        }

        let mut received: u64 = 0;
        let mut buffer: Vec<u8> = Vec::with_capacity(CHUNK);
        let mut flushed = tokio::time::Instant::now();
        loop {
            let due = (!buffer.is_empty()).then(|| flushed + FLUSH_EVERY);
            let chunk = tokio::select! {
                biased;
                () = self.cancel.cancelled() => {
                    let (back, _) = flush(part, &mut buffer).await;
                    return (back, Err(Failure::Final(Error::Cancelled)));
                }
                () = sleep_until(due), if due.is_some() => {
                    let (back, result) = flush(part, &mut buffer).await;
                    part = match back {
                        Some(p) => p,
                        None => return (None, Err(Failure::Final(lost(what)))),
                    };
                    if let Err(error) = result {
                        return (Some(part), Err(Failure::Final(error)));
                    }
                    flushed = tokio::time::Instant::now();
                    self.progress.report(part.len(), total, false);
                    continue;
                }
                chunk = response.chunk() => chunk,
            };
            let chunk = match chunk {
                Ok(Some(chunk)) => chunk,
                Ok(None) => break,
                Err(error) => {
                    let (back, result) = flush(part, &mut buffer).await;
                    return match result {
                        Ok(()) => (back, Err(classify(error, what))),
                        Err(e) => (back, Err(Failure::Final(e))),
                    };
                }
            };
            let mut bytes: &[u8] = &chunk;
            let mut too_many = false;
            if let Some(limit) = announced {
                let room = limit - received;
                if bytes.len() as u64 > room {
                    bytes = &bytes[..usize::try_from(room).unwrap_or(0)];
                    too_many = true;
                }
            }
            received += bytes.len() as u64;
            buffer.extend_from_slice(bytes);
            if buffer.len() >= CHUNK || too_many {
                let (back, result) = flush(part, &mut buffer).await;
                part = match back {
                    Some(p) => p,
                    None => return (None, Err(Failure::Final(lost(what)))),
                };
                if let Err(error) = result {
                    return (Some(part), Err(Failure::Final(error)));
                }
                flushed = tokio::time::Instant::now();
                self.progress.report(part.len(), total, false);
            }
            if too_many {
                return (
                    Some(part),
                    Err(Failure::Final(Error::Network(format!(
                        "{what}: the server sent more bytes than announced"
                    )))),
                );
            }
        }
        let (back, result) = flush(part, &mut buffer).await;
        let Some(part) = back else {
            return (None, Err(Failure::Final(lost(what))));
        };
        if let Err(error) = result {
            return (Some(part), Err(Failure::Final(error)));
        }
        self.progress.report(part.len(), total, false);
        if announced.is_some_and(|a| received < a)
            || range_size.is_some_and(|size| part.len() < size)
        {
            return (
                Some(part),
                Err(Failure::Transient(format!(
                    "{what}: the transfer ended early"
                ))),
            );
        }
        (Some(part), Ok(Step::Complete))
    }
}

async fn sleep_until(due: Option<tokio::time::Instant>) {
    match due {
        Some(at) => tokio::time::sleep_until(at).await,
        None => futures::future::pending().await,
    }
}

fn lost(what: &str) -> Error {
    Error::Io(io::Error::other(format!("{what}: partial file lost")))
}

/// Runs `op` on the partial file on the blocking thread pool and hands the file back.
pub(crate) async fn blocking<T: Send + 'static>(
    mut part: PartFile,
    op: impl FnOnce(&mut PartFile) -> Result<T> + Send + 'static,
) -> (Option<PartFile>, Result<T>) {
    match tokio::task::spawn_blocking(move || {
        let result = op(&mut part);
        (part, result)
    })
    .await
    {
        Ok((part, result)) => (Some(part), result),
        Err(e) => (
            None,
            Err(Error::Io(io::Error::other(format!("blocking task: {e}")))),
        ),
    }
}

/// Writes the buffered bytes to the partial file.
async fn flush(part: PartFile, buffer: &mut Vec<u8>) -> (Option<PartFile>, Result<()>) {
    if buffer.is_empty() {
        return (Some(part), Ok(()));
    }
    let data = std::mem::replace(buffer, Vec::with_capacity(CHUNK));
    blocking(part, move |p| p.write(&data).map_err(|e| p.error(e))).await
}

/// `bytes <first>-<last>/<size or *>`.
fn parse_content_range(value: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = value.trim().strip_prefix("bytes")?.trim_start();
    let (range, size) = rest.split_once('/')?;
    let (first, last) = range.split_once('-')?;
    let size = match size.trim() {
        "*" => None,
        s => Some(s.parse().ok()?),
    };
    Some((first.trim().parse().ok()?, last.trim().parse().ok()?, size))
}

#[cfg(test)]
mod tests {
    use super::parse_content_range;

    #[test]
    fn content_range_is_parsed() {
        assert_eq!(parse_content_range("bytes 5-9/10"), Some((5, 9, Some(10))));
        assert_eq!(parse_content_range("bytes 5-9/*"), Some((5, 9, None)));
        assert_eq!(parse_content_range("bytes */10"), None);
        assert_eq!(parse_content_range("items 5-9/10"), None);
    }
}
