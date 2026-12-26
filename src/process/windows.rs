//! A job object with a hidden console of its own.

use std::io;
use std::process::{Child, Command, ExitStatus};
use std::thread;
use std::time::Instant;

use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use super::job::Job;
use super::{POLL_INTERVAL, TERMINATION_GRACE};
use crate::console;

/// A process together with everything that it starts.
pub struct ProcessGroup {
    pub leader: Child,
    job: Job,
}

impl ProcessGroup {
    /// With a console of its own, a hook cannot draw over the screen, and no other window appears.
    pub fn spawn(command: &mut Command) -> io::Result<Self> {
        console::accept_ctrl_c()?;
        let (job, leader) = Job::spawn(command, CREATE_NO_WINDOW)?;
        Ok(Self { leader, job })
    }

    /// What a hook left running on purpose may go on after the leader has ended by itself.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.leader.try_wait()?;
        if status.is_some() {
            self.job.release()?;
        }
        Ok(status)
    }

    pub fn terminate(&mut self) -> io::Result<()> {
        // The open handle of the leader keeps its process id reserved.
        if console::ask_to_stop(self.leader.id()).is_ok() {
            let deadline = Instant::now() + TERMINATION_GRACE;
            while self.leader.try_wait()?.is_none() && Instant::now() < deadline {
                thread::sleep(POLL_INTERVAL);
            }
        }
        self.job.kill()?;
        self.leader.wait()?;
        Ok(())
    }
}
