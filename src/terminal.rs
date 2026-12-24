//! Owns the terminal: sets it up, runs the event loop, and always restores it.

use std::error::Error;
use std::io::{self, IsTerminal};
use std::mem::ManuallyDrop;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event};
use ratatui::crossterm::execute;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::app::App;
use crate::git::Repository;
use crate::ui;

/// How soon a finished git command shows up.
const BUSY_WAIT: Duration = Duration::from_millis(20);
/// How soon a termination signal is noticed.
const IDLE_WAIT: Duration = Duration::from_millis(200);

pub fn run(path: &Path) -> Result<(), Box<dyn Error>> {
    let repository = Repository::discover(path)?;
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("standard input and output must be a terminal".into());
    }
    let stop_requested = watch_signals()?;

    let mut session = Session::start()?;
    let events = read_events();
    // Declared after the session, so running git processes end before the terminal is restored.
    let mut app = App::new(repository);
    while !app.should_quit() && !stop_requested.load(Ordering::Relaxed) {
        app.advance();
        session.terminal.draw(|frame| ui::draw(frame, &mut app))?;
        wait_for_events(&mut app, &events)?;
    }
    Ok(())
}

/// Turns signals into a normal exit, so the terminal is restored and git is stopped.
fn watch_signals() -> io::Result<Arc<AtomicBool>> {
    let stop_requested = Arc::new(AtomicBool::new(false));
    for signal in [SIGHUP, SIGINT, SIGTERM] {
        signal_hook::flag::register(signal, Arc::clone(&stop_requested))?;
    }
    Ok(stop_requested)
}

/// Reads events on a separate thread. When the terminal window is closed, the read never
/// returns, and only a main thread that does not depend on it can still end the program.
fn read_events() -> Receiver<io::Result<Event>> {
    let (sender, events) = mpsc::channel();
    thread::spawn(move || {
        loop {
            let event = event::read();
            let is_last = event.is_err();
            if sender.send(event).is_err() || is_last {
                return;
            }
        }
    });
    events
}

/// Handles everything that has arrived, so fast typing does not wait for redraws.
fn wait_for_events(app: &mut App, events: &Receiver<io::Result<Event>>) -> io::Result<()> {
    let mut wait = if app.is_busy() { BUSY_WAIT } else { IDLE_WAIT };
    while !app.should_quit() {
        match events.recv_timeout(wait) {
            Ok(event) => app.handle_event(&event?),
            Err(RecvTimeoutError::Timeout) => return Ok(()),
            Err(RecvTimeoutError::Disconnected) => return Err(io::ErrorKind::UnexpectedEof.into()),
        }
        wait = Duration::ZERO;
    }
    Ok(())
}

struct Session {
    /// Never dropped: its destructor prints to stderr when it fails, which panics once the
    /// terminal window is closed. `Session` restores the cursor instead.
    terminal: ManuallyDrop<DefaultTerminal>,
}

impl Session {
    fn start() -> io::Result<Self> {
        // Also installs a panic hook that restores the terminal before the message is printed.
        let session = Self { terminal: ManuallyDrop::new(ratatui::try_init()?) };
        execute!(io::stdout(), EnableBracketedPaste)?;
        Ok(session)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Nothing more can be done if the terminal is already gone.
        let _ = execute!(io::stdout(), DisableBracketedPaste, Show);
        let _ = ratatui::try_restore();
    }
}
