//! One MCP connection over a byte stream: line framing, dispatch, per-connection limits,
//! cancellation and the end of the connection (F-J1, F-J8, F-J12, ADR 0216).
//!
//! Everything of a connection runs inside one future: the requests are futures in a
//! [`FuturesUnordered`], not spawned tasks. When the connection ends, dropping that
//! future drops every running request and with it every answer stream, which frees the
//! turn of the answer queue at once (F-J8).

use std::collections::HashMap;
use std::io;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures::future::{AbortHandle, Abortable, BoxFuture};
use futures::stream::{FuturesUnordered, Stream};
use futures::{FutureExt, StreamExt};
use kb_core::{CancellationToken, KnowledgeBase};
use serde_json::{Map, Value};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, BufWriter,
};

use crate::diag::{Level, log, method_label};
use crate::protocol::{
    Era, Incoming, Local, MAX_LINE_BYTES, RpcError, answer_locally, classify, code, error_line,
    finish, id_key, response_line,
};
use crate::tools::{self, BUSY, BUSY_ASK, BUSY_OTHER, Progress, ToolResult};

/// Most requests besides `ask` that run at the same time on one connection (ADR 0216).
pub(crate) const MAX_OTHER: usize = 8;

/// How long requests may still answer after the owner closed the connection, before
/// they are dropped.
const CLOSE_GRACE: Duration = Duration::from_millis(500);

/// How long queued lines may take to be written after the connection ended.
const DRAIN_LIMIT: Duration = Duration::from_secs(1);

/// One line read from the peer.
#[derive(Debug)]
pub(crate) enum LineRead {
    /// A line without its `\n`.
    Line(Vec<u8>),
    /// A line longer than the limit; its bytes were discarded while reading.
    TooLong,
}

/// Reads one line of at most `limit` bytes. At the end of the stream a last line
/// without `\n` still counts.
async fn read_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    limit: usize,
) -> io::Result<Option<LineRead>> {
    let mut line = Vec::new();
    let mut too_long = false;
    let mut any = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return Ok(any.then_some(if too_long {
                LineRead::TooLong
            } else {
                LineRead::Line(line)
            }));
        }
        any = true;
        let (take, found) = match available.iter().position(|&b| b == b'\n') {
            Some(position) => (position, true),
            None => (available.len(), false),
        };
        if !too_long {
            if line.len() + take > limit {
                too_long = true;
                line = Vec::new();
            } else {
                line.extend_from_slice(&available[..take]);
            }
        }
        reader.consume(if found { take + 1 } else { take });
        if found {
            return Ok(Some(if too_long {
                LineRead::TooLong
            } else {
                LineRead::Line(line)
            }));
        }
    }
}

/// The lines of `reader`, each at most `limit` bytes, as a stream (cancel-safe to poll
/// in a `select!`).
pub(crate) fn lines<R: AsyncRead + Unpin>(
    reader: R,
    limit: usize,
) -> impl Stream<Item = io::Result<LineRead>> {
    futures::stream::unfold(
        BufReader::with_capacity(64 * 1024, reader),
        move |mut reader| async move {
            match read_line(&mut reader, limit).await {
                Ok(None) => None,
                Ok(Some(line)) => Some((Ok(line), reader)),
                Err(error) => Some((Err(error), reader)),
            }
        },
    )
}

/// How a connection ended without an error of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ending {
    /// The input ended, the channel was shut down, or the output was closed in order.
    Closed,
    /// A write failed because the client closed the connection (ADR 0292): a normal
    /// end, not an error.
    ClientGone,
}

/// Whether a failed write means that the client closed its end: a closed pipe or
/// stdout (`BrokenPipe`, on Windows also for `ERROR_NO_DATA`, "the pipe is being
/// closed") or a reset connection (F-J8, ADR 0292).
pub(crate) fn client_gone(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::BrokenPipe
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
    )
}

/// The result of the writer after the input ended: a write that failed because the
/// client is gone is a normal end (ADR 0292).
pub(crate) fn after_drain(
    drained: Result<io::Result<()>, tokio::time::error::Elapsed>,
    ended: io::Result<()>,
) -> io::Result<Ending> {
    match (drained, ended) {
        (Ok(Err(error)), Ok(())) if client_gone(&error) => Ok(Ending::ClientGone),
        (Ok(Err(error)), Ok(())) => Err(error),
        (_, ended) => ended.map(|()| Ending::Closed),
    }
}

/// The result of a writer that ended while the input was still open.
pub(crate) fn writer_ended(result: io::Result<()>) -> io::Result<Ending> {
    match result {
        Ok(()) => Ok(Ending::Closed),
        Err(error) if client_gone(&error) => Ok(Ending::ClientGone),
        Err(error) => Err(error),
    }
}

/// Writes every queued line with `\n` and flushes when the queue is empty. Ends when
/// all senders are gone or a write fails.
pub(crate) async fn write_lines<W, L>(writer: W, mut queue: UnboundedReceiver<L>) -> io::Result<()>
where
    W: AsyncWrite + Unpin,
    L: AsRef<[u8]>,
{
    let mut writer = BufWriter::with_capacity(64 * 1024, writer);
    while let Some(line) = queue.next().await {
        writer.write_all(line.as_ref()).await?;
        writer.write_all(b"\n").await?;
        while let Ok(more) = queue.try_recv() {
            writer.write_all(more.as_ref()).await?;
            writer.write_all(b"\n").await?;
        }
        writer.flush().await?;
    }
    writer.flush().await?;
    writer.shutdown().await
}

/// Which limit a running request counts against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Ask,
    Other,
}

/// Serializes the answer of a running request on the blocking pool of the runtime: a
/// result of several megabytes takes longer than a tick to turn into a line (J04). A
/// panic while serializing is passed on to the request, which answers it as an internal
/// error.
async fn off_executor(build: Build) -> Answer {
    match tokio::task::spawn_blocking(build).await {
        Ok(answer) => answer,
        Err(error) => std::panic::resume_unwind(
            error
                .try_into_panic()
                .unwrap_or_else(|_| Box::new("serializing the answer was cancelled")),
        ),
    }
}

/// How a running request is stopped when the client cancels it (F-J8).
enum Stop {
    /// `ask` and `search`: their token.
    Token(CancellationToken),
    /// Everything without a token: the future is dropped.
    Abort(AbortHandle),
}

struct Entry {
    seq: u64,
    slot: Slot,
    stop: Stop,
    stopped: Arc<AtomicBool>,
    /// The result is there and only its line is being written: a cancel now comes too
    /// late and is passed over (F-J8).
    settled: Arc<AtomicBool>,
    method: String,
    started: Instant,
}

/// A request future that ended: its line, `None` if it was aborted, `Err` on panic.
struct Finished {
    key: String,
    seq: u64,
    id: Value,
    outcome: Result<Option<(String, Option<String>)>, ()>,
}

/// State of one connection.
struct Engine {
    kb: KnowledgeBase,
    out: UnboundedSender<String>,
    shutdown: CancellationToken,
    in_flight: HashMap<String, Entry>,
    ask_running: bool,
    others: usize,
    seq: u64,
    running: FuturesUnordered<BoxFuture<'static, Finished>>,
}

/// The output of a request future: its line and the error kind for the diagnostics.
type Answer = (String, Option<String>);

/// What a request future returns once its result is there: the step that turns the
/// result into its line, run by [`off_executor`].
type Build = Box<dyn FnOnce() -> Answer + Send>;

impl Engine {
    fn send(&self, line: String) {
        let _ = self.out.unbounded_send(line);
    }

    fn handle_line(&mut self, line: LineRead) {
        let line = match line {
            LineRead::TooLong => {
                log(
                    Level::Info,
                    format_args!("line longer than 16 MiB discarded"),
                );
                return self.send(error_line(
                    &Value::Null,
                    &RpcError::new(
                        code::PARSE_ERROR,
                        "Parse error: the line is longer than 16 MiB",
                    ),
                ));
            }
            LineRead::Line(line) => line,
        };
        match classify(&line) {
            None | Some(Incoming::Response) => {}
            Some(Incoming::Invalid { id, error }) => {
                log(
                    Level::Info,
                    format_args!("invalid message, code {}", error.code),
                );
                self.send(error_line(&id, &error));
            }
            Some(Incoming::Notification { method, params }) => {
                if method == "notifications/cancelled" {
                    self.cancel(&params);
                }
            }
            Some(Incoming::Request { id, method, params }) => self.request(id, method, params),
        }
    }

    /// Cancels a running request; unknown, finished or malformed cancels change nothing.
    fn cancel(&mut self, params: &Value) {
        let Some(request) = params.get("requestId") else {
            return;
        };
        let key = id_key(request);
        if self
            .in_flight
            .get(&key)
            .is_none_or(|entry| entry.settled.load(Ordering::SeqCst))
        {
            // Unknown, ended, or its result is already there (F-J8).
            return;
        }
        let Some(entry) = self.in_flight.remove(&key) else {
            return;
        };
        self.release(entry.slot);
        entry.stopped.store(true, Ordering::SeqCst);
        match entry.stop {
            Stop::Token(token) => token.cancel(),
            Stop::Abort(handle) => handle.abort(),
        }
        log(
            Level::Info,
            format_args!(
                "{} {key} cancelled by the client after {} ms",
                entry.method,
                entry.started.elapsed().as_millis()
            ),
        );
    }

    fn release(&mut self, slot: Slot) {
        match slot {
            Slot::Ask => self.ask_running = false,
            Slot::Other => self.others = self.others.saturating_sub(1),
        }
    }

    fn request(&mut self, id: Value, method: String, params: Value) {
        let key = id_key(&id);
        if self.in_flight.contains_key(&key) {
            log(
                Level::Info,
                format_args!("{} {key}: id still running", method_label(&method)),
            );
            return self.send(error_line(
                &id,
                &RpcError::new(
                    code::INVALID_REQUEST,
                    "Invalid Request: a request with this id is still running",
                ),
            ));
        }
        match answer_locally(&id, &method, &params) {
            Local::Answered(line) => {
                log(
                    Level::Debug,
                    format_args!("{} {key} answered", method_label(&method)),
                );
                self.send(line);
            }
            Local::NeedsKnowledgeBase(era, params) => match method.as_str() {
                "tools/call" => self.tools_call(id, key, era, params),
                "resources/list" => self.resources_list(id, key, era, params),
                _ => self.resources_read(id, key, era, params),
            },
        }
    }

    fn tool_line(id: &Value, era: Era, result: ToolResult) -> Answer {
        let kind = result
            .is_error
            .then(|| {
                result.structured["error"]["kind"]
                    .as_str()
                    .map(str::to_owned)
            })
            .flatten();
        (
            response_line(id, finish(era, false, result.into_map())),
            kind,
        )
    }

    fn tools_call(&mut self, id: Value, key: String, era: Era, params: Map<String, Value>) {
        let invalid =
            |message: &str| error_line(&id, &RpcError::new(code::INVALID_PARAMS, message));
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return self.send(invalid("Invalid params: name must be a text"));
        };
        let args = match params.get("arguments") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(args)) => args.clone(),
            Some(_) => return self.send(invalid("Invalid params: arguments must be an object")),
        };
        let method = format!("tools/call {name}");
        let immediate = |engine: &Engine, result: ToolResult| {
            let (line, kind) = Self::tool_line(&id, era, result);
            log(
                Level::Info,
                format_args!("{method} {key}: {}", kind.as_deref().unwrap_or("ok")),
            );
            engine.send(line);
        };
        let kb = self.kb.clone();
        match name {
            "search" => {
                let args = match tools::search_args(&args) {
                    Ok(args) => args,
                    Err(result) => return immediate(self, result),
                };
                if self.others >= MAX_OTHER {
                    return immediate(self, ToolResult::error(BUSY, BUSY_OTHER, None));
                }
                let token = self.shutdown.child_token();
                let stop = Stop::Token(token.clone());
                let future = async move {
                    let result = tools::search(kb, args, token).await;
                    Box::new(move || Self::tool_line(&id, era, result)) as Build
                };
                self.start(
                    key,
                    method,
                    Slot::Other,
                    stop,
                    Arc::default(),
                    future.boxed(),
                );
            }
            "ask" => {
                let args = match tools::ask_args(&args) {
                    Ok(args) => args,
                    Err(result) => return immediate(self, result),
                };
                if self.ask_running {
                    return immediate(self, ToolResult::error(BUSY, BUSY_ASK, None));
                }
                let token = self.shutdown.child_token();
                let stopped = Arc::new(AtomicBool::new(false));
                let progress = params
                    .get("_meta")
                    .and_then(|meta| meta.get("progressToken"))
                    .filter(|t| t.is_string() || t.is_i64() || t.is_u64())
                    .map(|token| Progress {
                        token: token.clone(),
                        sink: self.out.clone(),
                        stopped: Arc::clone(&stopped),
                    });
                let stop = Stop::Token(token.clone());
                let future = async move {
                    let result = tools::ask(kb, args, token, progress).await;
                    Box::new(move || Self::tool_line(&id, era, result)) as Build
                };
                self.start(key, method, Slot::Ask, stop, stopped, future.boxed());
            }
            "get_document" | "list_documents" => {
                let future = if name == "get_document" {
                    match tools::get_document_args(&args) {
                        Ok(args) => tools::get_document(kb, args).boxed(),
                        Err(result) => return immediate(self, result),
                    }
                } else {
                    match tools::list_args(&args) {
                        Ok(args) => tools::list_documents(kb, args).boxed(),
                        Err(result) => return immediate(self, result),
                    }
                };
                if self.others >= MAX_OTHER {
                    return immediate(self, ToolResult::error(BUSY, BUSY_OTHER, None));
                }
                let future = async move {
                    let result = future.await;
                    Box::new(move || Self::tool_line(&id, era, result)) as Build
                };
                self.start_abortable(key, method, future.boxed());
            }
            _ => self.send(invalid("Invalid params: unknown tool")),
        }
    }

    fn rpc_line(
        id: &Value,
        era: Era,
        cacheable: bool,
        result: Result<Map<String, Value>, RpcError>,
    ) -> Answer {
        match result {
            Ok(result) => (response_line(id, finish(era, cacheable, result)), None),
            Err(error) => {
                let kind = error
                    .data
                    .as_ref()
                    .and_then(|d| d.get("kind"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| Some(error.code.to_string()));
                (error_line(id, &error), kind)
            }
        }
    }

    fn resources_list(&mut self, id: Value, key: String, era: Era, params: Map<String, Value>) {
        let offset = match tools::resources_list_args(&params) {
            Ok(offset) => offset,
            Err(error) => return self.send(error_line(&id, &error)),
        };
        if self.others >= MAX_OTHER {
            return self.send(error_line(&id, &tools::own_error(BUSY, BUSY_OTHER)));
        }
        let kb = self.kb.clone();
        let future = async move {
            let result = tools::resources_list(kb, offset).await;
            Box::new(move || Self::rpc_line(&id, era, true, result)) as Build
        };
        self.start_abortable(key, "resources/list".into(), future.boxed());
    }

    fn resources_read(&mut self, id: Value, key: String, era: Era, params: Map<String, Value>) {
        let (uri, document) = match tools::resources_read_args(&params) {
            Ok(args) => args,
            Err(error) => return self.send(error_line(&id, &error)),
        };
        if self.others >= MAX_OTHER {
            return self.send(error_line(&id, &tools::own_error(BUSY, BUSY_OTHER)));
        }
        let kb = self.kb.clone();
        let future = async move {
            let result = tools::resources_read(kb, era, uri, document).await;
            Box::new(move || Self::rpc_line(&id, era, true, result)) as Build
        };
        self.start_abortable(key, "resources/read".into(), future.boxed());
    }

    fn start_abortable(&mut self, key: String, method: String, future: BoxFuture<'static, Build>) {
        let (handle, registration) = AbortHandle::new_pair();
        let future = Abortable::new(future, registration).map(Result::ok);
        self.start_inner(
            key,
            method,
            Slot::Other,
            Stop::Abort(handle),
            Arc::default(),
            future.boxed(),
        );
    }

    fn start(
        &mut self,
        key: String,
        method: String,
        slot: Slot,
        stop: Stop,
        stopped: Arc<AtomicBool>,
        future: BoxFuture<'static, Build>,
    ) {
        self.start_inner(key, method, slot, stop, stopped, future.map(Some).boxed());
    }

    fn start_inner(
        &mut self,
        key: String,
        method: String,
        slot: Slot,
        stop: Stop,
        stopped: Arc<AtomicBool>,
        future: BoxFuture<'static, Option<Build>>,
    ) {
        self.seq += 1;
        let seq = self.seq;
        match slot {
            Slot::Ask => self.ask_running = true,
            Slot::Other => self.others += 1,
        }
        let id: Value = serde_json::from_str(&key).unwrap_or(Value::Null);
        let settled = Arc::new(AtomicBool::new(false));
        self.in_flight.insert(
            key.clone(),
            Entry {
                seq,
                slot,
                stop,
                stopped,
                settled: Arc::clone(&settled),
                method,
                started: Instant::now(),
            },
        );
        let future = async move {
            let build = future.await?;
            settled.store(true, Ordering::SeqCst);
            Some(off_executor(build).await)
        };
        self.running.push(
            async move {
                let outcome = AssertUnwindSafe(future)
                    .catch_unwind()
                    .await
                    .map_err(|_| ());
                Finished {
                    key,
                    seq,
                    id,
                    outcome,
                }
            }
            .boxed(),
        );
    }

    fn finish(&mut self, finished: Finished) {
        if self.in_flight.get(&finished.key).map(|e| e.seq) != Some(finished.seq) {
            // Cancelled by the client: no answer (F-J8).
            return;
        }
        let Some(entry) = self.in_flight.remove(&finished.key) else {
            return;
        };
        self.release(entry.slot);
        let elapsed = entry.started.elapsed().as_millis();
        match finished.outcome {
            Ok(Some((line, kind))) => {
                log(
                    Level::Info,
                    format_args!(
                        "{} {} in {elapsed} ms: {}",
                        entry.method,
                        finished.key,
                        kind.as_deref().unwrap_or("ok")
                    ),
                );
                self.send(line);
            }
            Ok(None) => {}
            Err(()) => {
                log(
                    Level::Error,
                    format_args!("{} {}: panicked", entry.method, finished.key),
                );
                self.send(error_line(
                    &finished.id,
                    &RpcError::new(code::INTERNAL_ERROR, "Internal error"),
                ));
            }
        }
    }
}

enum Event {
    WriterEnded(io::Result<()>),
    Finished(Finished),
    Line(Option<io::Result<LineRead>>),
    Shutdown,
    GraceOver,
}

/// Serves one connection until the peer ends it, a read or write fails, or `shutdown`
/// is cancelled. On shutdown, running requests are cancelled through their tokens and
/// may answer for a short grace period. A write that fails because the client closed
/// the connection is a normal end ([`Ending::ClientGone`], ADR 0292).
pub(crate) async fn serve<R, W>(
    kb: KnowledgeBase,
    reader: R,
    writer: W,
    shutdown: CancellationToken,
) -> io::Result<Ending>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let (out, queue) = mpsc::unbounded();
    let mut engine = Engine {
        kb,
        out,
        shutdown: shutdown.child_token(),
        in_flight: HashMap::new(),
        ask_running: false,
        others: 0,
        seq: 0,
        running: FuturesUnordered::new(),
    };
    let writing = write_lines(writer, queue);
    futures::pin_mut!(writing);
    let lines = lines(reader, MAX_LINE_BYTES);
    futures::pin_mut!(lines);
    let mut closing: Option<tokio::time::Instant> = None;
    let ended: io::Result<()> = loop {
        let grace = closing.unwrap_or_else(tokio::time::Instant::now);
        // Lines that have arrived are handled before running requests go on, so that a
        // cancel sent right behind its request reaches the token before the facade is
        // called (F-J8).
        let event = tokio::select! {
            biased;
            result = &mut writing => Event::WriterEnded(result),
            line = lines.next(), if closing.is_none() => Event::Line(line),
            () = shutdown.cancelled(), if closing.is_none() => Event::Shutdown,
            Some(finished) = engine.running.next(), if !engine.running.is_empty() => Event::Finished(finished),
            () = tokio::time::sleep_until(grace), if closing.is_some() => Event::GraceOver,
        };
        match event {
            Event::WriterEnded(result) => {
                log(Level::Info, format_args!("connection ended: output closed"));
                // Dropping the engine drops every running request (F-J8).
                return writer_ended(result);
            }
            Event::Finished(finished) => engine.finish(finished),
            Event::Line(None) => {
                log(Level::Info, format_args!("connection ended: input closed"));
                break Ok(());
            }
            Event::Line(Some(Err(error))) => {
                log(Level::Info, format_args!("connection ended: read failed"));
                break Err(error);
            }
            Event::Line(Some(Ok(line))) => engine.handle_line(line),
            Event::Shutdown => {
                engine.shutdown.cancel();
                closing = Some(tokio::time::Instant::now() + CLOSE_GRACE);
            }
            Event::GraceOver => break Ok(()),
        }
        if closing.is_some() && engine.running.is_empty() {
            break Ok(());
        }
    };
    // Drops every running request and its answer stream at once (F-J8).
    drop(engine);
    after_drain(tokio::time::timeout(DRAIN_LIMIT, writing).await, ended)
}
