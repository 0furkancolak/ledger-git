//! The console of Windows: what this program does with its own, and Ctrl+C for that of a child.

use std::env;
use std::io;
use std::os::windows::process::CommandExt;
use std::process::{Command, ExitCode, Stdio};

use windows_sys::Win32::System::Console::{
    AttachConsole, CTRL_C_EVENT, GenerateConsoleCtrlEvent, SetConsoleCtrlHandler,
};
#[cfg(feature = "gui")]
use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};
use windows_sys::Win32::System::Threading::DETACHED_PROCESS;
use windows_sys::core::BOOL;

/// Not in the help, because only this program itself uses it.
const STOP_OPTION: &str = "--press-ctrl-c-in-console-of";
/// Ctrl+C always reaches everything in a console, which has the number 0 for this.
const WHOLE_CONSOLE: u32 = 0;

/// A program started with Ctrl+C switched off passes that on to everything it starts. Git needs it to
/// be on, because it is how git is asked to stop.
pub fn accept_ctrl_c() -> io::Result<()> {
    // SAFETY: without a handler the call only changes whether Ctrl+C is ignored.
    check(unsafe { SetConsoleCtrlHandler(None, 0) })
}

/// Presses Ctrl+C in the console of `process`, so that git can remove its lock files. A program can
/// only do that in the console it belongs to, so a second copy of this program goes there.
pub fn ask_to_stop(process: u32) -> io::Result<()> {
    let mut helper = Command::new(env::current_exe()?);
    helper.args([STOP_OPTION, &process.to_string()]).creation_flags(DETACHED_PROCESS);
    let status = helper.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other("the process has no console")) }
}

/// The process whose console this copy of the program was started for, if it was.
pub fn process_to_stop(mut arguments: impl Iterator<Item = String>) -> Option<u32> {
    if arguments.next()? != STOP_OPTION {
        return None;
    }
    arguments.next()?.parse().ok()
}

pub fn press_ctrl_c(process: u32) -> ExitCode {
    match press_ctrl_c_in(process) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn press_ctrl_c_in(process: u32) -> io::Result<()> {
    // SAFETY: the calls take numbers, and no handler, which means that Ctrl+C is ignored here.
    unsafe {
        check(AttachConsole(process))?;
        check(SetConsoleCtrlHandler(None, 1))?;
        check(GenerateConsoleCtrlEvent(CTRL_C_EVENT, WHOLE_CONSOLE))
    }
}

/// Whether Windows opened the console only for this program, as it does after a double click or for
/// an entry of the Start menu.
#[cfg(feature = "gui")]
pub fn is_ours_alone() -> bool {
    let mut processes = [0; 2];
    // SAFETY: the pointer and the length describe the array.
    unsafe { GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) == 1 }
}

/// Closes the empty console beside the window.
#[cfg(feature = "gui")]
pub fn leave_if_ours_alone() {
    if is_ours_alone() {
        // SAFETY: the call takes nothing. Writing to the console only fails from now on. Should
        // leaving fail, the console merely stays open.
        unsafe { FreeConsole() };
    }
}

fn check(result: BOOL) -> io::Result<()> {
    if result == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
