//! The compiled program in a real pseudo terminal.

mod common;

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use common::{TestRepository, is_running, recorded_pid, wait_until};
use rustix::fs::{Mode, OFlags};
use rustix::process::{Pid, Signal, kill_process};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, Winsize, tcgetattr, tcsetwinsize};

const PROGRAM: &str = env!("CARGO_BIN_EXE_git-client");
const CONTROL_S: &[u8] = b"\x13";
const LEAVE_ALTERNATE_SCREEN: &str = "\x1b[?1049l";

struct Session {
    program: Child,
    keyboard: File,
    /// Kept open so the terminal settings can still be read after the program ended.
    terminal: OwnedFd,
    output: Arc<Mutex<Vec<u8>>>,
}

impl Session {
    fn start(test: &TestRepository) -> Self {
        let controller = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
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
        let output = collect_output(keyboard.try_clone().unwrap());
        Self { program, keyboard, terminal, output }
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

fn collect_output(mut screen: File) -> Arc<Mutex<Vec<u8>>> {
    let output = Arc::new(Mutex::new(Vec::new()));
    let collected = Arc::clone(&output);
    thread::spawn(move || {
        let mut chunk = [0; 4096];
        while let Ok(count @ 1..) = screen.read(&mut chunk) {
            collected.lock().unwrap().extend_from_slice(&chunk[..count]);
        }
    });
    output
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
    test.install_hook("pre-commit", "sleep 300 & echo $! > .git/pid; wait");
    test.write("staged.txt", "x\n");
    test.git(["add", "staged.txt"]);
    let mut session = Session::start(&test);
    session.wait_for("staged.txt");
    session.send(b"c");
    session.wait_for("Ctrl+S");
    session.send(b"Message");
    session.send(CONTROL_S);
    let pid_file = test.file(".git/pid");
    wait_until("the hook runs", || recorded_pid(&pid_file).is_some());

    kill_process(Pid::from_child(&session.program), Signal::TERM).unwrap();
    assert!(session.wait_for_exit().success());
    session.assert_terminal_is_restored();
    let hook = recorded_pid(&pid_file).unwrap();
    wait_until("the hook is gone", || !is_running(&hook));
    assert_eq!(test.commit_count(), 0);
}

#[test]
fn reports_problems_without_touching_the_screen() {
    let directory = tempfile::tempdir().unwrap();
    let outside = Command::new(PROGRAM).arg(directory.path()).output().unwrap();
    assert!(!outside.status.success());
    assert!(String::from_utf8_lossy(&outside.stderr).starts_with("git-client: "));
    assert!(outside.stdout.is_empty());

    let test = TestRepository::empty();
    let piped = Command::new(PROGRAM).arg(test.path()).stdin(Stdio::null()).output().unwrap();
    assert!(!piped.status.success());
    assert!(String::from_utf8_lossy(&piped.stderr).contains("must be a terminal"));

    let help = Command::new(PROGRAM).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).starts_with("Usage: git-client"));
}
