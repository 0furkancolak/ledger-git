//! Opens the real window on macOS and ends it with a signal.
#![cfg(all(feature = "gui", target_os = "macos"))]

mod common;

use std::process::{Child, Command, Stdio};

use common::{TestRepository, wait_until};
use rustix::process::{Pid, Signal, kill_process};

/// Written by a filter that git runs when the open window looks at the changed file.
const SIGN_OF_LIFE: &str = ".git/looked";

fn open_window(test: &TestRepository) -> Child {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ledger-git"));
    command.arg("--gui").arg(test.path()).stdin(Stdio::null()).spawn().unwrap()
}

#[test]
fn signals_close_the_window() {
    let test = TestRepository::with_commit(&[(".gitattributes", "a.txt filter=sign\n"), ("a.txt", "a\n")]);
    test.git(["config", "filter.sign.clean", "touch .git/looked; cat"]);
    // Git only reads a changed file again when it has the same size.
    test.write("a.txt", "b\n");
    for signal in [Signal::TERM, Signal::INT, Signal::HUP] {
        let sign = test.file(SIGN_OF_LIFE);
        let _ = std::fs::remove_file(&sign);
        let mut program = open_window(&test);
        wait_until("the window has read the repository", || sign.exists());
        assert_eq!(program.try_wait().unwrap(), None, "the window stays open");
        kill_process(Pid::from_child(&program), signal).unwrap();
        let mut status = None;
        wait_until("the program ends", || {
            status = program.try_wait().unwrap();
            status.is_some()
        });
        assert!(status.unwrap().success(), "{signal:?}");
        assert!(!test.file(".git/index.lock").exists());
    }
}
