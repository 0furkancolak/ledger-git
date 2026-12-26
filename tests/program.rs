//! The compiled program without a terminal.

mod common;

use std::process::{Command, Stdio};

use common::TestRepository;

const PROGRAM: &str = env!("CARGO_BIN_EXE_ledger-git");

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
