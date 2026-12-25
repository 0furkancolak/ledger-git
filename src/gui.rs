//! The window. It draws the same state as the terminal screen, and hands the same keys to it.

use std::error::Error;
use std::fmt::Display;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App as Application, Bounds, Context, KeyBinding, TitlebarOptions, Window, WindowBounds, WindowOptions,
    px, size,
};
use gpui_component::Root;

use crate::app::{App, Scope};
use crate::git::Repository;
use crate::opening::{self, Opening};
use crate::signals;

mod blame;
mod calendar;
mod commands;
mod components;
mod details;
mod diff;
mod display;
mod draft;
mod files;
mod graph;
mod grouped;
mod icons;
mod input;
mod keys;
mod layout;
mod overlay;
mod palette;
mod palette_view;
mod people;
mod ref_labels;
mod rows;
mod selection;
mod sheet;
mod stashes;
mod statistics;
mod theme;
mod timeline;
mod view;
mod welcome;

use view::MainView;
use welcome::Welcome;

const INITIAL_WIDTH: f32 = 1200.0;
const INITIAL_HEIGHT: f32 = 760.0;
const SMALLEST_WIDTH: f32 = 560.0;
const SMALLEST_HEIGHT: f32 = 380.0;

/// How soon a termination signal is noticed.
const SIGNAL_WAIT: Duration = Duration::from_millis(80);

/// Shows the window until it is closed. Without a path, it opens the repository of the current
/// directory, or asks for one.
pub fn run(path: Option<&Path>) -> Result<(), Box<dyn Error>> {
    let opening = match path {
        Some(path) => Opening::Repository(Repository::discover(path)?),
        None => opening::from_directory(&std::env::current_dir()?),
    };
    if !display::is_available() {
        return Err(
            "there is no display to open a window on (DISPLAY and WAYLAND_DISPLAY are not set)".into()
        );
    }
    let stop_requested = signals::watch()?;

    display::application().with_assets(icons::Icons).run(move |cx| {
        gpui_component::init(cx);
        cx.bind_keys(key_bindings());
        cx.on_action(|_: &keys::Quit, cx| cx.quit());
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.set_menus([gpui::Menu::new("ledger-git").items([gpui::MenuItem::action("Quit", keys::Quit)])]);
        quit_when_asked(stop_requested, cx);
        open_window(opening, cx);
    });
    Ok(())
}

fn quit_when_asked(stop_requested: Arc<AtomicBool>, cx: &Application) {
    cx.spawn(async move |cx| {
        while !stop_requested.load(Ordering::Relaxed) {
            cx.background_executor().timer(SIGNAL_WAIT).await;
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn open_window(opening: Opening, cx: &Application) {
    let connected = display::connect(cx);
    cx.spawn(async move |cx| {
        if let Err(error) = connected.await {
            fail(&error);
        }
        let options = cx.update(|cx| window_options(cx));
        let window = cx.open_window(options, |window, cx| cx.new(|cx| first_page(opening, window, cx)));
        if let Err(error) = window.await {
            fail(&error);
        }
        cx.update(|cx| cx.activate(true));
    })
    .detach();
}

/// Ends the program at once. On macOS, quitting the application would report success. Nothing is
/// running yet that would have to be stopped.
fn fail(error: &impl Display) -> ! {
    let _ = writeln!(io::stderr(), "ledger-git: the window could not be opened: {error:#}");
    std::process::exit(1)
}

fn first_page(opening: Opening, window: &mut Window, cx: &mut Context<Root>) -> Root {
    match opening {
        Opening::Repository(repository) => repository_page(repository, window, cx),
        Opening::Choice { problem } => {
            window.set_window_title("ledger-git");
            let welcome = cx.new(|cx| Welcome::new(problem, window, cx));
            Root::new(welcome, window, cx)
        }
    }
}

/// Replaces whatever the window shows.
fn show_repository(repository: Repository, window: &mut Window, cx: &mut Application) {
    window.replace_root(cx, |window, cx| repository_page(repository, window, cx));
}

fn repository_page(repository: Repository, window: &mut Window, cx: &mut Context<Root>) -> Root {
    let directory = repository.root().file_name().unwrap_or_default();
    window.set_window_title(&format!("{} - ledger-git", crate::text::printable_path(directory.as_ref())));
    let mut app = App::new(repository);
    app.set_scope(Scope::AllBranches);
    let view = cx.new(|cx| MainView::new(app, window, cx));
    Root::new(view, window, cx)
}

fn window_options(cx: &Application) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
            cx,
        ))),
        window_min_size: Some(size(px(SMALLEST_WIDTH), px(SMALLEST_HEIGHT))),
        titlebar: Some(TitlebarOptions { title: Some("ledger-git".into()), ..Default::default() }),
        app_id: Some("ledger-git".to_owned()),
        ..Default::default()
    }
}

fn key_bindings() -> Vec<KeyBinding> {
    let context = Some(keys::CONTEXT);
    vec![
        KeyBinding::new(shortcut("cmd-q", "ctrl-q"), keys::Quit, None),
        KeyBinding::new(shortcut("cmd-w", "ctrl-w"), keys::Quit, None),
        KeyBinding::new("tab", keys::NextPanel, context),
        KeyBinding::new("shift-tab", keys::PreviousPanel, context),
        KeyBinding::new("escape", keys::Leave, context),
        KeyBinding::new(shortcut("cmd-s", "ctrl-s"), keys::Commit, context),
        KeyBinding::new(shortcut("cmd-f", "ctrl-f"), keys::Search, context),
        KeyBinding::new(shortcut("cmd-k", "ctrl-k"), keys::Commands, context),
        // An input field uses this key itself.
        KeyBinding::new(shortcut("cmd-c", "ctrl-c"), keys::Copy, Some("Ledger && !Input")),
        KeyBinding::new("up", keys::PreviousEntry, Some(keys::PALETTE_INPUT)),
        KeyBinding::new("down", keys::NextEntry, Some(keys::PALETTE_INPUT)),
        KeyBinding::new("escape", keys::Leave, Some(keys::PALETTE_INPUT)),
    ]
}

fn shortcut(on_macos: &'static str, elsewhere: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { on_macos } else { elsewhere }
}
