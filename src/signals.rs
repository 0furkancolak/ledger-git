//! Turns requests to end the program into a normal exit, so running git processes are stopped.

use std::io;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The flag becomes true when the program has been asked to stop.
#[cfg(unix)]
pub fn watch() -> io::Result<Arc<AtomicBool>> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

    let stop_requested = Arc::new(AtomicBool::new(false));
    for signal in [SIGHUP, SIGINT, SIGTERM] {
        signal_hook::flag::register(signal, Arc::clone(&stop_requested))?;
    }
    Ok(stop_requested)
}

/// The flag becomes true with Ctrl+C, Ctrl+Break or when the console is closed.
#[cfg(windows)]
pub fn watch() -> io::Result<Arc<AtomicBool>> {
    use std::sync::OnceLock;
    use std::sync::atomic::Ordering;
    use std::thread;

    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
    use windows_sys::core::BOOL;

    const HANDLED: BOOL = 1;
    static STOP_REQUESTED: OnceLock<Arc<AtomicBool>> = OnceLock::new();

    /// Windows calls this on a thread of its own. After the console was closed it ends the program
    /// as soon as this returns, so it waits until the program has ended itself.
    unsafe extern "system" fn request_stop(event: u32) -> BOOL {
        if let Some(stop_requested) = STOP_REQUESTED.get() {
            stop_requested.store(true, Ordering::Relaxed);
        }
        if !matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
            loop {
                thread::park();
            }
        }
        HANDLED
    }

    let stop_requested = Arc::clone(STOP_REQUESTED.get_or_init(Arc::default));
    // SAFETY: the handler is a function that lives as long as the program.
    if unsafe { SetConsoleCtrlHandler(Some(request_stop), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(stop_requested)
}
