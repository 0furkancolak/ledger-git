//! The compiled program in a real pseudo terminal.

mod common;

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use common::{TestRepository, is_running, recorded_pid, wait_until};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{Mode, OFlags};
use rustix::io::{FdFlags, fcntl_setfd};
use rustix::process::{Pid, Signal, kill_process};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, Winsize, tcgetattr, tcsetwinsize};

const PROGRAM: &str = env!("CARGO_BIN_EXE_ledger-git");
const CONTROL_S: &[u8] = b"\x13";
const SHOW_CURSOR: &str = "\x1b[?25h";
const LEAVE_ALTERNATE_SCREEN: &str = "\x1b[?1049l";

static STARTING: Mutex<()> = Mutex::new(());

struct Session {
    program: Child,
    keyboard: File,
    /// Kept open so the terminal settings can still be read after the program ended.
    terminal: OwnedFd,
    output: Arc<Mutex<Vec<u8>>>,
    is_closed: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
}

impl Session {
    fn start(test: &TestRepository) -> Self {
        // A program started by another test must not inherit the controlling side before it is
        // marked, or closing it here would not close the terminal.
        let _start_one_at_a_time = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
        let controller = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        fcntl_setfd(&controller, FdFlags::CLOEXEC).unwrap();
        grantpt(&controller).unwrap();
        unlockpt(&controller).unwrap();
        let name = ptsname(&controller, Vec::new()).unwrap();
        let terminal = rustix::fs::open(name, OFlags::RDWR | OFlags::NOCTTY, Mode::empty()).unwrap();
        let size = Winsize { ws_row: 30, ws_col: 140, ws_xpixel: 0, ws_ypixel: 0 };
        tcsetwinsize(&terminal, size).unwrap();

        let stdio = || Stdio::from(terminal.try_clone().unwrap());
        let program = Command::new(PROGRAM)
            .arg(test.path())
            .stdin(stdio())
            .stdout(stdio())
            .stderr(stdio())
            .spawn()
            .unwrap();
        let keyboard = File::from(controller);
        let output = Arc::default();
        let is_closed = Arc::default();
        let reader =
            collect_output(keyboard.try_clone().unwrap(), Arc::clone(&output), Arc::clone(&is_closed));
        Self { program, keyboard, terminal, output, is_closed, reader: Some(reader) }
    }

    fn output(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    fn wait_for(&self, text: &str) {
        wait_until(&format!("{text:?} is printed"), || self.output().contains(text));
    }

    fn send(&mut self, keys: &[u8]) {
        self.keyboard.write_all(keys).unwrap();
    }

    /// Closes the controlling side, as a terminal window does when it is closed.
    fn close_window(&mut self) {
        self.is_closed.store(true, Ordering::Relaxed);
        self.reader.take().unwrap().join().unwrap();
        self.keyboard = File::open("/dev/null").unwrap();
    }

    fn wait_for_exit(&mut self) -> ExitStatus {
        let mut status = None;
        wait_until("the program ends", || {
            status = self.program.try_wait().unwrap();
            status.is_some()
        });
        status.unwrap()
    }

    fn assert_terminal_is_restored(&self) {
        self.wait_for(LEAVE_ALTERNATE_SCREEN);
        assert!(self.output().rfind(SHOW_CURSOR) > self.output().rfind("\x1b[?25l"));
        let modes = tcgetattr(&self.terminal).unwrap().local_modes;
        assert!(modes.contains(LocalModes::ICANON | LocalModes::ECHO));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Only matters when a test failed before the program ended.
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

fn collect_output(mut screen: File, output: Arc<Mutex<Vec<u8>>>, stop: Arc<AtomicBool>) -> JoinHandle<()> {
    let pause = Timespec { tv_sec: 0, tv_nsec: 20_000_000 };
    thread::spawn(move || {
        let mut chunk = [0; 4096];
        while !stop.load(Ordering::Relaxed) {
            if poll(&mut [PollFd::new(&screen, PollFlags::IN)], Some(&pause)).unwrap() == 0 {
                continue;
            }
            let Ok(count @ 1..) = screen.read(&mut chunk) else { return };
            output.lock().unwrap().extend_from_slice(&chunk[..count]);
        }
    })
}

/// Starts a commit whose hook does not end by itself, and returns the hook's process id.
fn start_endless_commit(test: &TestRepository) -> (Session, String) {
    test.install_hook("pre-commit", "sleep 300 & echo $! > .git/pid; wait");
    test.write("staged.txt", "x\n");
    test.git(["add", "staged.txt"]);
    let mut session = Session::start(test);
    session.wait_for("staged.txt");
    session.send(b"c");
    session.wait_for("Ctrl+S");
    session.send(b"Message");
    session.send(CONTROL_S);
    let pid_file = test.file(".git/pid");
    wait_until("the hook runs", || recorded_pid(&pid_file).is_some());
    (session, recorded_pid(&pid_file).unwrap())
}

#[test]
fn commits_through_the_terminal_and_restores_it() {
    let test = TestRepository::empty();
    test.write("yeni.txt", "içerik\n");
    let mut session = Session::start(&test);
    session.wait_for("yeni.txt");
    session.wait_for("+içerik");
    session.send(b"\t ");
    session.wait_for("Staged");
    session.send(b"c");
    session.wait_for("Ctrl+S");
    session.send("Merhaba".as_bytes());
    session.send(CONTROL_S);
    session.wait_for("Committed");
    session.send(b"q");
    assert!(session.wait_for_exit().success());
    session.assert_terminal_is_restored();
    assert_eq!(test.git(["log", "--format=%s"]).trim(), "Merhaba");
}

#[test]
fn a_termination_signal_stops_git_and_restores_the_terminal() {
    let test = TestRepository::empty();
    let (mut session, hook) = start_endless_commit(&test);
    kill_process(Pid::from_child(&session.program), Signal::TERM).unwrap();
    assert!(session.wait_for_exit().success());
    session.assert_terminal_is_restored();
    wait_until("the hook is gone", || !is_running(&hook));
    assert_eq!(test.commit_count(), 0);
}

#[test]
fn closing_the_window_stops_the_program_and_git() {
    let test = TestRepository::empty();
    let (mut session, hook) = start_endless_commit(&test);
    session.close_window();
    // The exit code matters little here, a crash would.
    assert_eq!(session.wait_for_exit().signal(), None);
    wait_until("the hook is gone", || !is_running(&hook));
    assert!(!test.file(".git/index.lock").exists());
    assert_eq!(test.commit_count(), 0);
}

#[test]
fn reports_problems_without_touching_the_screen() {
    let directory = tempfile::tempdir().unwrap();
    let outside = Command::new(PROGRAM).arg(directory.path()).output().unwrap();
    assert!(!outside.status.success());
    assert!(String::from_utf8_lossy(&outside.stderr).starts_with("ledger-git: "));
    assert!(outside.stdout.is_empty());

    let test = TestRepository::empty();
    let piped = Command::new(PROGRAM).arg(test.path()).stdin(Stdio::null()).output().unwrap();
    assert!(!piped.status.success());
    assert!(String::from_utf8_lossy(&piped.stderr).contains("must be a terminal"));

    let help = Command::new(PROGRAM).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).starts_with("Usage: ledger-git"));
}

/// Asks for a window where none can open, and returns what the program says about it.
#[cfg(any(not(feature = "gui"), target_os = "linux"))]
fn refused_window() -> String {
    let test = TestRepository::empty();
    let mut command = Command::new(PROGRAM);
    command.arg("--gui").arg(test.path()).env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    String::from_utf8(output.stderr).unwrap()
}

#[test]
#[cfg(not(feature = "gui"))]
fn a_program_without_the_window_says_how_to_get_it() {
    assert!(refused_window().contains("cargo install --locked --path . --features gui"));
}

#[test]
#[cfg(all(feature = "gui", target_os = "linux"))]
fn a_window_without_a_display_is_an_error() {
    assert!(refused_window().contains("there is no display"));
}

/// The program as part of an application of macOS, started as the Finder does it.
#[cfg(all(feature = "gui", target_os = "linux"))]
fn application(directory: &std::path::Path) -> Command {
    let programs = directory.join("ledger-git.app/Contents/MacOS");
    std::fs::create_dir_all(&programs).unwrap();
    let program = programs.join("ledger-git");
    std::fs::hard_link(PROGRAM, &program).or_else(|_| std::fs::copy(PROGRAM, &program).map(drop)).unwrap();
    let mut command = Command::new(program);
    command.current_dir("/").env_clear().env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin").stdin(Stdio::null());
    command
}

/// Without a display no window opens, but the message tells that it was tried.
#[test]
#[cfg(all(feature = "gui", target_os = "linux"))]
fn an_application_without_arguments_opens_the_window() {
    let directory = tempfile::tempdir().unwrap();
    let output = application(directory.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stderr).unwrap().contains("there is no display"));
}

#[test]
#[cfg(all(feature = "gui", target_os = "linux"))]
fn an_unreachable_display_is_an_error() {
    let directory = tempfile::tempdir().unwrap();
    let nowhere = directory.path().join("no-such-socket");
    let output = application(directory.path())
        .env("WAYLAND_DISPLAY", nowhere)
        .env("XDG_RUNTIME_DIR", directory.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let explanation = String::from_utf8(output.stderr).unwrap();
    assert!(explanation.contains("the window could not be opened"), "{explanation}");
}
