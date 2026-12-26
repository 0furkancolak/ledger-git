//! Runs a child process with a time limit, an output limit and cancellation, and
//! stops its whole process group when it is cut short, so no hook outlives it.

use std::fmt;
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

#[cfg(test)]
mod tests;

const POLL_INTERVAL: Duration = Duration::from_millis(5);
/// How long a cancelled process may take to clean up (git removes its lock files).
const TERMINATION_GRACE: Duration = Duration::from_secs(2);
/// How long to wait for output after exit. A hook may leave a background process
/// that keeps the pipe open, so end of file is not guaranteed.
const OUTPUT_GRACE: Duration = Duration::from_secs(1);
const READ_CHUNK: usize = 64 * 1024;

#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// What to do when a process writes more than `Request::output_limit` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overflow {
    StopProcess,
    DiscardExcess,
}

#[derive(Debug)]
pub struct Request {
    pub stdin: Option<Vec<u8>>,
    pub timeout: Duration,
    pub output_limit: usize,
    pub overflow: Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completeness {
    Complete,
    /// The output limit was reached.
    Truncated,
    /// The process exited but something still holds its output open.
    StillOpen,
}

#[derive(Debug)]
pub struct Output {
    /// `None` when the process was stopped at the output limit.
    pub status: Option<ExitStatus>,
    pub stdout: Vec<u8>,
    pub stdout_completeness: Completeness,
    pub stderr: Vec<u8>,
}

#[derive(Debug)]
pub enum ProcessError {
    Io(io::Error),
    TimedOut(Duration),
    Cancelled,
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::TimedOut(limit) => write!(f, "timed out after {} s", limit.as_secs_f32()),
            Self::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl std::error::Error for ProcessError {}

impl From<io::Error> for ProcessError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn run(command: &mut Command, request: Request, cancel: &CancelToken) -> Result<Output, ProcessError> {
    if cancel.is_cancelled() {
        return Err(ProcessError::Cancelled);
    }
    let stdin = if request.stdin.is_some() { Stdio::piped() } else { Stdio::null() };
    detach_from_terminal(command).stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = spawn(command)?;

    feed_stdin(&mut child, request.stdin);
    let stdout = Capture::start(child.stdout.take(), request.output_limit, request.overflow);
    let stderr = Capture::start(child.stderr.take(), request.output_limit, Overflow::DiscardExcess);

    let status = match supervise(&mut child, &stdout, request.timeout, cancel)? {
        Ending::Exited(status) => Some(status),
        Ending::StoppedAtLimit => None,
    };
    let (stdout, stdout_completeness) = stdout.finish();
    let (stderr, _) = stderr.finish();
    Ok(Output { status, stdout, stdout_completeness, stderr })
}

/// A session of its own has no terminal, so a hook cannot draw over the screen through
/// `/dev/tty`. It is also a process group of its own, which `terminate_group` relies on.
fn detach_from_terminal(command: &mut Command) -> &mut Command {
    // SAFETY: the closure runs between fork and exec, where only async-signal-safe calls are
    // allowed. It makes a single `setsid` system call and does not allocate.
    unsafe { command.pre_exec(|| Ok(rustix::process::setsid().map(drop)?)) }
}

/// macOS cannot create a pipe that is closed on exec from the start. Another process that is
/// started in between inherits it, and the output would only end when both have ended.
fn spawn(command: &mut Command) -> io::Result<Child> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    command.spawn()
}

fn feed_stdin(child: &mut Child, input: Option<Vec<u8>>) {
    if let (Some(mut pipe), Some(input)) = (child.stdin.take(), input) {
        // The child may exit without reading; its exit status tells what happened.
        thread::spawn(move || drop(pipe.write_all(&input)));
    }
}

enum Ending {
    Exited(ExitStatus),
    StoppedAtLimit,
}

fn supervise(
    child: &mut Child,
    stdout: &Capture,
    timeout: Duration,
    cancel: &CancelToken,
) -> Result<Ending, ProcessError> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Ending::Exited(status));
        }
        if cancel.is_cancelled() {
            terminate_group(child)?;
            return Err(ProcessError::Cancelled);
        }
        if Instant::now() >= deadline {
            terminate_group(child)?;
            return Err(ProcessError::TimedOut(timeout));
        }
        if stdout.stopped_at_limit() {
            terminate_group(child)?;
            return Ok(Ending::StoppedAtLimit);
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// The leader is reaped last: until then its process group id cannot be reused,
/// so the signals cannot reach an unrelated process.
fn terminate_group(child: &mut Child) -> io::Result<()> {
    let group = Pid::from_child(child);
    // Signalling fails only when every member has already exited.
    let _ = kill_process_group(group, Signal::TERM);
    let deadline = Instant::now() + TERMINATION_GRACE;
    while !has_exited(group)? && Instant::now() < deadline {
        thread::sleep(POLL_INTERVAL);
    }
    let _ = kill_process_group(group, Signal::KILL);
    child.wait()?;
    Ok(())
}

fn has_exited(pid: Pid) -> io::Result<bool> {
    let without_reaping = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    Ok(waitid(WaitId::Pid(pid), without_reaping)?.is_some())
}

/// Collects a stream on its own thread, so a full pipe never blocks the child.
struct Capture {
    shared: Arc<CaptureState>,
    finished: Receiver<()>,
}

#[derive(Default)]
struct CaptureState {
    bytes: Mutex<Vec<u8>>,
    truncated: AtomicBool,
    stopped: AtomicBool,
}

impl CaptureState {
    fn lock(&self) -> MutexGuard<'_, Vec<u8>> {
        self.bytes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps what fits below `limit` and records whether something was dropped.
    fn append(&self, chunk: &[u8], limit: usize) {
        let mut bytes = self.lock();
        let kept = chunk.len().min(limit - bytes.len());
        bytes.extend_from_slice(&chunk[..kept]);
        if kept < chunk.len() {
            self.truncated.store(true, Ordering::Relaxed);
        }
    }
}

impl Capture {
    fn start(stream: Option<impl Read + Send + 'static>, limit: usize, overflow: Overflow) -> Self {
        let shared = Arc::new(CaptureState::default());
        let (finish, finished) = mpsc::channel();
        if let Some(stream) = stream {
            let state = Arc::clone(&shared);
            thread::spawn(move || {
                read_into(stream, &state, limit, overflow);
                // The receiver is gone when the process was cancelled.
                let _ = finish.send(());
            });
        }
        Self { shared, finished }
    }

    fn stopped_at_limit(&self) -> bool {
        self.shared.stopped.load(Ordering::Relaxed)
    }

    fn finish(self) -> (Vec<u8>, Completeness) {
        let reached_end = self.finished.recv_timeout(OUTPUT_GRACE).is_ok();
        let bytes = std::mem::take(&mut *self.shared.lock());
        let completeness = if self.shared.truncated.load(Ordering::Relaxed) {
            Completeness::Truncated
        } else if reached_end {
            Completeness::Complete
        } else {
            Completeness::StillOpen
        };
        (bytes, completeness)
    }
}

fn read_into(mut stream: impl Read, state: &CaptureState, limit: usize, overflow: Overflow) {
    let mut chunk = vec![0; READ_CHUNK];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(count) => state.append(&chunk[..count], limit),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return,
        }
        if overflow == Overflow::StopProcess && state.truncated.load(Ordering::Relaxed) {
            state.stopped.store(true, Ordering::Relaxed);
            return;
        }
    }
}
