//! Owns the terminal: sets it up, runs the event loop, and always restores it.

use std::error::Error;
use std::io::{self, IsTerminal};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste};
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
    // Declared after the session, so running git processes end before the terminal is restored.
    let mut app = App::new(repository);
    while !app.should_quit() && !stop_requested.load(Ordering::Relaxed) {
        app.advance();
        session.terminal.draw(|frame| ui::draw(frame, &mut app))?;
        wait_for_events(&mut app)?;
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

/// Handles everything that has arrived, so fast typing does not wait for redraws.
fn wait_for_events(app: &mut App) -> io::Result<()> {
    let mut wait = if app.is_busy() { BUSY_WAIT } else { IDLE_WAIT };
    while !app.should_quit() && event::poll(wait)? {
        app.handle_event(&event::read()?);
        wait = Duration::ZERO;
    }
    Ok(())
}

struct Session {
    terminal: DefaultTerminal,
}

impl Session {
    fn start() -> io::Result<Self> {
        // Also installs a panic hook that restores the terminal before the message is printed.
        let session = Self { terminal: ratatui::try_init()? };
        execute!(io::stdout(), EnableBracketedPaste)?;
        Ok(session)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Nothing more can be done if the terminal is already gone.
        let _ = execute!(io::stdout(), DisableBracketedPaste);
        ratatui::restore();
    }
}
