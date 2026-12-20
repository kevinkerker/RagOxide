//! Output through a thread of its own.
//!
//! Progress callbacks and the asynchronous work only put text into a channel; a
//! dedicated thread writes it. So a slow reader (a terminal, a pipe, a file on a slow
//! disk) never blocks a callback or the executor (`kb_core::ProgressCallback`: "must
//! return quickly and must not block"). Text keeps the order in which it was sent, over
//! both streams.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use futures::channel::oneshot;
use kb_core::CancellationToken;

/// The two output streams of a program run, given to the library by the program (or a
/// test).
pub struct Console {
    /// Standard output: only the checked result (text) or JSON lines.
    pub stdout: Box<dyn Write + Send>,
    /// Standard error: notices, phases, diagnostics.
    pub stderr: Box<dyn Write + Send>,
    /// `true` if standard error is a terminal; only then is the text of an answer shown
    /// while it is written.
    pub stderr_is_terminal: bool,
}

enum Message {
    Stdout(String),
    Stderr(String),
    Close,
}

/// How writing to standard output ended.
#[derive(Debug)]
pub(crate) enum StdoutState {
    /// Everything was written.
    Written,
    /// The reader closed the stream (`BrokenPipe`); nothing more was written.
    ReaderClosed,
    /// Writing failed for another reason (reported on standard error).
    Failed,
}

struct Shared {
    reader_closed: AtomicBool,
    failed: AtomicBool,
}

/// Sends text to the output thread. Cheap to clone; sending never blocks.
#[derive(Clone)]
pub(crate) struct Output {
    sender: mpsc::Sender<Message>,
    stderr_is_terminal: bool,
}

impl Output {
    /// Queues text for standard output.
    pub(crate) fn out(&self, text: impl Into<String>) {
        // The thread only stops after `Close`; a failed send can only happen after that.
        let _ = self.sender.send(Message::Stdout(text.into()));
    }

    /// Queues text for standard error.
    pub(crate) fn err(&self, text: impl Into<String>) {
        let _ = self.sender.send(Message::Stderr(text.into()));
    }

    /// `true` if standard error is a terminal.
    pub(crate) fn stderr_is_terminal(&self) -> bool {
        self.stderr_is_terminal
    }
}

/// The running output thread.
pub(crate) struct OutputThread {
    sender: mpsc::Sender<Message>,
    done: oneshot::Receiver<Box<dyn Write + Send>>,
    shared: Arc<Shared>,
}

impl OutputThread {
    /// Starts the thread. When the reader of standard output goes away, or writing to it
    /// fails, `on_stdout_lost` is cancelled so that running work ends.
    pub(crate) fn start(console: Console, on_stdout_lost: CancellationToken) -> (Output, Self) {
        let (sender, receiver) = mpsc::channel::<Message>();
        let (done_sender, done) = oneshot::channel();
        let shared = Arc::new(Shared {
            reader_closed: AtomicBool::new(false),
            failed: AtomicBool::new(false),
        });
        let thread_shared = Arc::clone(&shared);
        let Console {
            mut stdout,
            mut stderr,
            stderr_is_terminal,
        } = console;
        std::thread::spawn(move || {
            let mut stdout_open = true;
            for message in receiver {
                match message {
                    Message::Stdout(text) => {
                        if !stdout_open {
                            continue;
                        }
                        if let Err(error) = stdout
                            .write_all(text.as_bytes())
                            .and_then(|()| stdout.flush())
                        {
                            stdout_open = false;
                            if error.kind() == io::ErrorKind::BrokenPipe {
                                thread_shared.reader_closed.store(true, Ordering::SeqCst);
                            } else {
                                let _ = writeln!(
                                    stderr,
                                    "error: io: cannot write standard output: {error}"
                                );
                                let _ = stderr.flush();
                                thread_shared.failed.store(true, Ordering::SeqCst);
                            }
                            on_stdout_lost.cancel();
                        }
                    }
                    Message::Stderr(text) => {
                        // Standard error is best effort: a closed stderr changes nothing.
                        let _ = stderr
                            .write_all(text.as_bytes())
                            .and_then(|()| stderr.flush());
                    }
                    Message::Close => break,
                }
            }
            // Close standard output (a file of `--output` is then complete and closed)
            // and hand standard error back.
            drop(stdout);
            let _ = done_sender.send(stderr);
        });
        let output = Output {
            sender: sender.clone(),
            stderr_is_terminal,
        };
        (
            output,
            Self {
                sender,
                done,
                shared,
            },
        )
    }

    /// Writes everything queued so far, stops the thread, closes standard output and
    /// tells how it ended; standard error comes back for messages after the run. Text
    /// sent after this is dropped.
    pub(crate) async fn finish(self) -> (StdoutState, Box<dyn Write + Send>) {
        let _ = self.sender.send(Message::Close);
        let stderr: Box<dyn Write + Send> = match self.done.await {
            Ok(stderr) => stderr,
            Err(_) => Box::new(io::sink()),
        };
        let state = if self.shared.failed.load(Ordering::SeqCst) {
            StdoutState::Failed
        } else if self.shared.reader_closed.load(Ordering::SeqCst) {
            StdoutState::ReaderClosed
        } else {
            StdoutState::Written
        };
        (state, stderr)
    }
}
