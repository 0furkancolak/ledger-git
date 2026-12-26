use std::path::Path;

use super::*;

const LONG: Duration = Duration::from_secs(30);

fn shell(script: &str, directory: &Path) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]).current_dir(directory);
    command
}

fn request(timeout: Duration) -> Request {
    Request { stdin: None, timeout, output_limit: 1024, overflow: Overflow::StopProcess }
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + LONG;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        thread::sleep(POLL_INTERVAL);
    }
}

/// A process id that `sh` wrote to a file, once the line is complete.
fn recorded_pid(file: &Path) -> Option<Pid> {
    let text = std::fs::read_to_string(file).ok()?;
    Pid::from_raw(text.strip_suffix('\n')?.parse().ok()?)
}

fn assert_gone(pid: Pid) {
    wait_until("the background process is gone", || !is_running(pid));
}

/// An orphan may stay a zombie when the container's init does not reap it.
fn is_running(pid: Pid) -> bool {
    let state = Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().unwrap();
    let state = String::from_utf8_lossy(&state.stdout).trim().to_owned();
    !state.is_empty() && !state.starts_with('Z')
}

const BACKGROUND_SLEEP: &str = "sleep 300 & echo $! > pid; wait";

#[test]
fn passes_input_and_collects_both_streams() {
    let directory = tempfile::tempdir().unwrap();
    let mut command = shell("cat; echo problem >&2; exit 3", directory.path());
    let request = Request { stdin: Some(b"hello".to_vec()), ..request(LONG) };
    let output = run(&mut command, request, &CancelToken::default()).unwrap();
    assert_eq!(output.stdout, b"hello");
    assert_eq!(output.stderr, b"problem\n");
    assert_eq!(output.status.unwrap().code(), Some(3));
    assert_eq!(output.stdout_completeness, Completeness::Complete);
}

#[test]
fn a_process_gets_a_session_without_the_terminal() {
    let directory = tempfile::tempdir().unwrap();
    let mut command = shell("read line", directory.path());
    let mut child = detach_from_terminal(&mut command).stdin(Stdio::piped()).spawn().unwrap();
    let pid = Pid::from_child(&child);
    assert_eq!(rustix::process::getsid(Some(pid)).unwrap(), pid);
    assert_eq!(rustix::process::getpgid(Some(pid)).unwrap(), pid);
    terminate_group(&mut child).unwrap();
}

#[test]
fn a_timeout_stops_the_whole_group() {
    let directory = tempfile::tempdir().unwrap();
    let mut command = shell(BACKGROUND_SLEEP, directory.path());
    let error = run(&mut command, request(Duration::from_millis(500)), &CancelToken::default()).unwrap_err();
    assert!(matches!(error, ProcessError::TimedOut(_)));
    assert_gone(recorded_pid(&directory.path().join("pid")).unwrap());
}

#[test]
fn cancelling_stops_even_a_group_that_ignores_the_request() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("pid");
    let mut command = shell(&format!("trap '' TERM; {BACKGROUND_SLEEP}"), directory.path());
    let cancel = CancelToken::default();
    thread::scope(|scope| {
        let running = scope.spawn(|| run(&mut command, request(LONG), &cancel));
        wait_until("the script has started", || recorded_pid(&pid_file).is_some());
        cancel.cancel();
        assert!(matches!(running.join().unwrap(), Err(ProcessError::Cancelled)));
    });
    assert_gone(recorded_pid(&pid_file).unwrap());
}

#[test]
fn a_cancelled_token_starts_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let cancel = CancelToken::default();
    cancel.cancel();
    let result = run(&mut shell("touch started", directory.path()), request(LONG), &cancel);
    assert!(matches!(result, Err(ProcessError::Cancelled)));
    assert!(!directory.path().join("started").exists());
}

#[test]
fn endless_output_is_stopped_at_the_limit() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(&mut shell("yes", directory.path()), request(LONG), &CancelToken::default()).unwrap();
    assert_eq!(output.stdout.len(), 1024);
    assert_eq!(output.stdout_completeness, Completeness::Truncated);
}

#[test]
fn excess_output_can_be_discarded_without_stopping() {
    let directory = tempfile::tempdir().unwrap();
    let mut command = shell("head -c 500000 /dev/zero; touch done", directory.path());
    let request = Request { overflow: Overflow::DiscardExcess, ..request(LONG) };
    let output = run(&mut command, request, &CancelToken::default()).unwrap();
    assert!(output.status.unwrap().success());
    assert_eq!(output.stdout.len(), 1024);
    assert!(directory.path().join("done").exists());
}

#[test]
fn a_background_process_holding_the_pipe_does_not_block() {
    let directory = tempfile::tempdir().unwrap();
    let mut command = shell("echo early; sleep 300 & echo $! > pid", directory.path());
    let output = run(&mut command, request(LONG), &CancelToken::default()).unwrap();
    assert_eq!(output.stdout, b"early\n");
    assert_eq!(output.stdout_completeness, Completeness::StillOpen);
    let background = recorded_pid(&directory.path().join("pid")).unwrap();
    rustix::process::kill_process(background, Signal::KILL).unwrap();
}

#[test]
fn a_missing_program_is_an_error() {
    let result = run(&mut Command::new("no-such-program-here"), request(LONG), &CancelToken::default());
    assert!(matches!(result, Err(ProcessError::Io(error)) if error.kind() == io::ErrorKind::NotFound));
}

/// macOS cannot open a pipe that is closed on exec from the start. A process started in between
/// by another thread would hold it open, and the output would seem to have no end.
#[test]
fn processes_started_at_the_same_time_do_not_share_their_pipes() {
    const THREADS: usize = 8;
    const RUNS: usize = 40;
    let run_all = |seconds: &str| {
        for _ in 0..RUNS {
            let output =
                run(Command::new("sleep").arg(seconds), request(LONG), &CancelToken::default()).unwrap();
            assert_eq!(output.stdout_completeness, Completeness::Complete);
        }
    };
    thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| run_all("0"));
        }
        let lasting = || run(Command::new("sleep").arg("2"), request(LONG), &CancelToken::default()).unwrap();
        for _ in 0..THREADS * 4 {
            scope.spawn(lasting);
            thread::sleep(POLL_INTERVAL);
        }
    });
}
