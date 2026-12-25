//! The window. It draws the same state as the terminal screen, and hands the same keys to it.

use std::cell::RefCell;
use std::error::Error;
use std::io::{self, Write};
use std::path::Path;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App as Application, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_component::Root;

use crate::app::{App, Scope};
use crate::git::Repository;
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

use view::MainView;

const INITIAL_WIDTH: f32 = 1200.0;
const INITIAL_HEIGHT: f32 = 760.0;
const SMALLEST_WIDTH: f32 = 560.0;
const SMALLEST_HEIGHT: f32 = 380.0;

/// Shows the window until it is closed.
pub fn run(path: &Path) -> Result<(), Box<dyn Error>> {
    let repository = Repository::discover(path)?;
    if !display::is_available() {
        return Err(
            "there is no display to open a window on (DISPLAY and WAYLAND_DISPLAY are not set)".into()
        );
    }
    let stop_requested = signals::watch()?;
    let failure = Rc::new(RefCell::new(None));

    gpui_platform::application().with_assets(icons::Icons).run({
        let failure = Rc::clone(&failure);
        move |cx| {
            gpui_component::init(cx);
            cx.bind_keys(key_bindings());
            cx.on_action(|_: &keys::Quit, cx| cx.quit());
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            cx.set_menus([gpui::Menu::new("ledger-git").items([gpui::MenuItem::action("Quit", keys::Quit)])]);

            let window = cx.open_window(window_options(&repository, cx), |window, cx| {
                let mut app = App::new(repository);
                app.set_scope(Scope::AllBranches);
                let view = cx.new(|cx| MainView::new(app, stop_requested, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(error) = window.await {
                    // On macOS quitting ends the process, so nothing after `run` would report it.
                    let _ = writeln!(io::stderr(), "ledger-git: the window could not be opened: {error}");
                    *failure.borrow_mut() = Some("no window was opened");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        }
    });
    let failure = failure.borrow_mut().take();
    failure.map_or(Ok(()), |failure| Err(failure.into()))
}

fn window_options(repository: &Repository, cx: &Application) -> WindowOptions {
    let directory = repository.root().file_name().unwrap_or_default();
    let title = format!("{} - ledger-git", crate::text::printable_path(directory.as_ref()));
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
            cx,
        ))),
        window_min_size: Some(size(px(SMALLEST_WIDTH), px(SMALLEST_HEIGHT))),
        titlebar: Some(TitlebarOptions { title: Some(title.into()), ..Default::default() }),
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
