//! A temporary repository that does not depend on the settings of the machine.

// Each test file uses only some of these helpers.
#![allow(dead_code)]

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Once;
use std::thread;
use std::time::{Duration, Instant};

use ledger_git::git::Repository;
use ledger_git::process::{self, CancelToken, Output, Overflow, Request};
use tempfile::TempDir;

pub mod screen;

const PATIENCE: Duration = Duration::from_secs(30);
const LARGEST_OUTPUT: usize = 64 * 1024 * 1024;

/// Some tests expect words of git, which on macOS follow the language of the system.
fn make_git_speak_english() {
    static ONCE: Once = Once::new();
    // SAFETY: the tests read and write the environment only through the standard library, which
    // has a lock for it.
    ONCE.call_once(|| unsafe { std::env::set_var("LANGUAGE", "en") });
}

pub struct TestRepository {
    directory: TempDir,
}

impl TestRepository {
    pub fn empty() -> Self {
        make_git_speak_english();
        let repository = Self { directory: tempfile::tempdir().unwrap() };
        repository.git(["init", "--quiet", "--initial-branch=main"]);
        for (name, value) in [
            ("user.name", "Test Kişisi"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", ".git/hooks"),
            ("core.excludesFile", "/dev/null"),
            // Git for Windows changes the ends of lines otherwise.
            ("core.autocrlf", "false"),
        ] {
            repository.git(["config", name, value]);
        }
        repository
    }

    pub fn with_commit(files: &[(&str, &str)]) -> Self {
        let repository = Self::empty();
        for (path, content) in files {
            repository.write(path, content);
        }
        repository.git(["add", "--all"]);
        repository.git(["commit", "--quiet", "--message=Initial"]);
        repository
    }

    pub fn path(&self) -> &Path {
        self.directory.path()
    }

    pub fn file(&self, path: impl AsRef<Path>) -> PathBuf {
        self.path().join(path)
    }

    pub fn open(&self) -> Repository {
        Repository::discover(self.path()).unwrap()
    }

    pub fn write(&self, path: impl AsRef<Path>, content: impl AsRef<[u8]>) {
        let file = self.file(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    pub fn git<S: AsRef<OsStr>>(&self, arguments: impl IntoIterator<Item = S>) -> String {
        let output = self.run_git(arguments);
        assert!(output.status.unwrap().success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    }

    /// For a command that is expected to fail, such as a merge with a conflict.
    pub fn git_fails<S: AsRef<OsStr>>(&self, arguments: impl IntoIterator<Item = S>) {
        assert!(!self.run_git(arguments).status.unwrap().success());
    }

    /// Starts git the way the program does, so that neither inherits the pipes of the other.
    fn run_git<S: AsRef<OsStr>>(&self, arguments: impl IntoIterator<Item = S>) -> Output {
        let mut command = Command::new("git");
        command.current_dir(self.path()).args(arguments);
        let overflow = Overflow::StopProcess;
        let request = Request { stdin: None, timeout: PATIENCE, output_limit: LARGEST_OUTPUT, overflow };
        process::run(&mut command, request, &CancelToken::default()).unwrap()
    }

    pub fn commit_count(&self) -> usize {
        self.git(["rev-list", "--all", "--count"]).trim().parse().unwrap()
    }

    /// Adds many commits quickly, oldest first, with the subjects `Commit 1` to `Commit <count>`.
    pub fn import_commits(&self, count: usize) {
        let stream: String = (1..=count)
            .map(|number| {
                let message = format!("Commit {number}");
                let time = 1_700_000_000 + number;
                format!(
                    "commit refs/heads/main\ncommitter A <a@example.invalid> {time} +0000\ndata {}\n{message}\n",
                    message.len()
                )
            })
            .collect();
        self.write(".git/import", stream);
        let input = fs::File::open(self.file(".git/import")).unwrap();
        let mut import = Command::new("git");
        import.current_dir(self.path()).args(["fast-import", "--quiet"]).stdin(input);
        assert!(import.status().unwrap().success());
    }

    pub fn install_hook(&self, name: &str, script: &str) {
        let hook = Path::new(".git/hooks").join(name);
        self.write(&hook, format!("#!/bin/sh\n{script}\n"));
        make_executable(&self.file(&hook));
    }
}

#[cfg(unix)]
fn make_executable(file: &Path) {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Git for Windows looks at the first line of a hook instead of its mode.
#[cfg(windows)]
fn make_executable(_: &Path) {}

pub fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !condition() {
        assert!(Instant::now() < deadline, "gave up waiting until {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// The process id a hook wrote to a file, once the line is complete.
pub fn recorded_pid(file: &Path) -> Option<String> {
    fs::read_to_string(file).ok()?.strip_suffix('\n').map(str::to_owned)
}

/// An orphan that ended may stay listed as a zombie, which counts as gone.
#[cfg(unix)]
pub fn is_running(pid: &str) -> bool {
    let output = Command::new("ps").args(["-o", "stat=", "-p", pid]).output().unwrap();
    let state = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    !state.is_empty() && !state.starts_with('Z')
}

/// The shell of Git for Windows has process ids of its own, which only its own `ps` knows.
#[cfg(windows)]
pub fn is_running(pid: &str) -> bool {
    let list = Command::new("ps").args(["-p", pid]).output().unwrap();
    String::from_utf8_lossy(&list.stdout).split_whitespace().any(|word| word == pid)
}
