//! A process group in a session of its own.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus};
use std::thread;
use std::time::Instant;

use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

use super::{POLL_INTERVAL, TERMINATION_GRACE};

#[cfg(test)]
mod tests;

/// A process together with everything that it starts.
pub struct ProcessGroup {
    pub leader: Child,
}

impl ProcessGroup {
    /// A session of its own has no terminal, so a hook cannot draw over the screen through
    /// `/dev/tty`. It is also a process group of its own, which `terminate` relies on.
    pub fn spawn(command: &mut Command) -> io::Result<Self> {
        // SAFETY: the closure runs between fork and exec, where only async-signal-safe calls are
        // allowed. It makes a single `setsid` system call and does not allocate.
        unsafe { command.pre_exec(|| Ok(rustix::process::setsid().map(drop)?)) };
        Ok(Self { leader: command.spawn()? })
    }

    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.leader.try_wait()
    }

    /// The leader is reaped last: until then its process group id cannot be reused,
    /// so the signals cannot reach an unrelated process.
    pub fn terminate(&mut self) -> io::Result<()> {
        let group = Pid::from_child(&self.leader);
        // Signalling fails only when every member has already exited.
        let _ = kill_process_group(group, Signal::TERM);
        let deadline = Instant::now() + TERMINATION_GRACE;
        while !has_exited(group)? && Instant::now() < deadline {
            thread::sleep(POLL_INTERVAL);
        }
        let _ = kill_process_group(group, Signal::KILL);
        self.leader.wait()?;
        Ok(())
    }
}

fn has_exited(pid: Pid) -> io::Result<bool> {
    let without_reaping = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    Ok(waitid(WaitId::Pid(pid), without_reaping)?.is_some())
}
