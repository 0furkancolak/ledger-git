//! Getting new commits from other repositories, without ever asking for a password.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::{GitError, Repository, read_list, run_action};
use crate::process::CancelToken;

#[cfg(test)]
mod tests;

const FETCH_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const OPENSSH_NAMES: [&str; 2] = ["ssh", "ssh.exe"];
/// Fails instead of asking on the terminal.
const SSH_WITHOUT_QUESTIONS: &str = "-oBatchMode=yes";

/// How far the current branch and its upstream have moved apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Distance {
    pub ahead: usize,
    pub behind: usize,
}

impl Distance {
    /// Reads `+2 -1`, as `git status` prints it.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (ahead, behind) = text.split_once(' ')?;
        Some(Self {
            ahead: ahead.strip_prefix('+')?.parse().ok()?,
            behind: behind.strip_prefix('-')?.parse().ok()?,
        })
    }
}

impl Repository {
    /// Updates the remote branches and tags. Local branches and files stay as they are.
    pub fn fetch(&self, cancel: &CancelToken) -> Result<(), GitError> {
        if read_list(self.reading_command().arg("remote"), cancel)?.is_empty() {
            return Err(GitError::NoRemote);
        }
        let mut command = self.command();
        // Saved credentials still work; only questions are turned off.
        command.env("GIT_ASKPASS", "").env("SSH_ASKPASS_REQUIRE", "never");
        self.keep_ssh_quiet(&mut command, cancel)?;
        command.args(["-c", "credential.interactive=false", "fetch", "--quiet", "--all"]);
        run_action(&mut command, None, FETCH_TIMEOUT, cancel)
    }

    fn keep_ssh_quiet(&self, command: &mut Command, cancel: &CancelToken) -> Result<(), GitError> {
        let configured = match std::env::var("GIT_SSH_COMMAND") {
            Ok(from_environment) => from_environment,
            Err(_) => {
                let mut question = self.reading_command();
                question.args(["config", "--get", "--default=ssh", "core.sshCommand"]);
                String::from_utf8_lossy(&read_list(&mut question, cancel)?).trim_end().to_owned()
            }
        };
        if let Some(quiet) = without_questions(&configured) {
            command.env("GIT_SSH_COMMAND", quiet);
        }
        Ok(())
    }
}

/// `None` for programs other than OpenSSH, which may not know the option.
fn without_questions(ssh_command: &str) -> Option<String> {
    let (program, arguments) = ssh_command.trim().split_once(' ').unwrap_or((ssh_command.trim(), ""));
    let is_openssh =
        Path::new(program).file_name().is_some_and(|name| OPENSSH_NAMES.iter().any(|known| name == *known));
    is_openssh.then(|| format!("{program} {SSH_WITHOUT_QUESTIONS} {arguments}").trim_end().to_owned())
}
