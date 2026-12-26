//! Boxes drawn over the window: errors, the keys, and a whole commit message.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, SharedString, div, px, relative};
use gpui_component::ActiveTheme;

use super::components::{icon_button, key_label, text_button, title};
use super::icons::{self, icon};
use super::rows::shortened;
use super::theme::{Palette, RADIUS, SMALL_SIZE};
use super::view::MainView;
use crate::app::Dialog;
use crate::text::printable_line;

const WIDTH: f32 = 560.0;
/// Every line is laid out, also those that are scrolled away.
const MOST_LINES: usize = 500;

const CONTROL: &str = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };

/// `^` stands for the Control or Command key.
struct Shortcut(&'static [&'static str], &'static str);

struct ShortcutGroup {
    title: &'static str,
    shortcuts: &'static [Shortcut],
}

const SHORTCUTS: [ShortcutGroup; 3] = [
    ShortcutGroup {
        title: "Move around",
        shortcuts: &[
            Shortcut(&["^K"], "Every command, branch and tag"),
            Shortcut(&["1", "2", "3", "4"], "Changes, history, stashes, statistics"),
            Shortcut(&["Enter"], "On to the files, and on to the diff"),
            Shortcut(&["Tab", "Shift+Tab"], "From the commits to the files, to the diff, and back"),
            Shortcut(&["↑", "↓"], "Select a row, or scroll the diff"),
            Shortcut(&["PgUp", "PgDn", "G"], "Page up, page down, to the end"),
            Shortcut(&["Esc"], "One step back, or cancel the running work"),
        ],
    },
    ShortcutGroup {
        title: "Commit",
        shortcuts: &[
            Shortcut(&["Space"], "Stage or unstage the file, hunk or marked lines"),
            Shortcut(&["S", "U"], "Only stage, only unstage"),
            Shortcut(&["N", "P"], "Next or previous hunk"),
            Shortcut(&["C"], "Write a commit message"),
            Shortcut(&["^S", "^Enter"], "Commit"),
        ],
    },
    ShortcutGroup {
        title: "Look up",
        shortcuts: &[
            Shortcut(&["/", "^F"], "Search commits, with filters"),
            Shortcut(&["Shift+Click"], "Compare the selected commit with this one"),
            Shortcut(&["^C"], "Copy the marked lines of the diff"),
            Shortcut(&["B"], "Switch to another branch"),
            Shortcut(&["F"], "Fetch from the remotes"),
            Shortcut(&["A"], "Commits of all branches, or only of the current one"),
            Shortcut(&["V", "T"], "One or two diff columns, light or dark"),
            Shortcut(&["M"], "Show the whole commit message"),
            Shortcut(&["R"], "Read everything again"),
            Shortcut(&["^Q", "^W"], "Quit"),
        ],
    },
];

impl MainView {
    pub fn render_overlay(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let (path, color, heading, content) = match &self.app.dialog {
            // The window has other places for these.
            Dialog::None | Dialog::CommitMessage | Dialog::Search | Dialog::Branches(_) => return None,
            Dialog::CommitDetails(_) => {
                let message = self.app.commit_message.as_deref().unwrap_or("Loading…");
                let text = self.scrollable_text().children(text_lines(message)).into_any_element();
                (icons::COMMIT, palette.muted, "Commit message", text)
            }
            Dialog::Help(_) => {
                let groups = SHORTCUTS.iter().map(|group| shortcut_group(group, &palette));
                let text = self.scrollable_text().flex().flex_col().gap(px(16.0)).children(groups);
                (icons::KEYBOARD, palette.muted, "Keyboard shortcuts", text.into_any_element())
            }
            Dialog::Error { explanation, .. } => {
                (icons::ALERT, palette.error, "That did not work", self.render_error(explanation, cx))
            }
        };
        let close = icon_button("close-overlay", icons::CLOSE, "Close (Esc)", &palette)
            .on_click(cx.listener(|view, _, window, cx| view.close_overlay(window, cx)));
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .pl(px(16.0))
            .pr(px(8.0))
            .py(px(8.0))
            .child(icon(path, 16.0, color))
            .child(title(heading).flex_1())
            .child(close);
        Some(self.render_card(header, content, cx))
    }

    fn render_card(&self, header: Div, content: AnyElement, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let card = div()
            .id("overlay-card")
            .occlude()
            .w(px(WIDTH))
            .max_w(relative(0.94))
            .max_h(relative(0.9))
            .pb(px(8.0))
            .flex()
            .flex_col()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.panel)
            .shadow_lg()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(content);
        div()
            .id("overlay")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::black().opacity(0.25))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, window, cx| view.close_overlay(window, cx)),
            )
            .child(card)
            .into_any_element()
    }

    fn scrollable_text(&self) -> gpui::Stateful<Div> {
        div()
            .id("overlay-text")
            .flex_initial()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.overlay_scroll)
            .px(px(16.0))
            .pb(px(8.0))
    }

    /// What git or a hook wrote, whose columns are often aligned.
    fn render_error(&self, explanation: &str, cx: &Context<Self>) -> AnyElement {
        let text = self
            .scrollable_text()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(SMALL_SIZE))
            .children(text_lines(explanation));
        let close = text_button("close-error", "Close")
            .on_click(cx.listener(|view, _, window, cx| view.close_overlay(window, cx)));
        div()
            .flex_initial()
            .min_h_0()
            .flex()
            .flex_col()
            .child(text)
            .child(div().flex_none().flex().justify_end().px(px(16.0)).py(px(8.0)).child(close))
            .into_any_element()
    }
}

fn shortcut_group(group: &ShortcutGroup, palette: &Palette) -> Div {
    let line = |Shortcut(keys, meaning): &Shortcut| {
        let keys = keys.iter().map(|key| key_label(key.replace('^', CONTROL), palette));
        div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .child(div().flex_1().min_w_0().truncate().child(*meaning))
            .child(div().flex_none().flex().gap(px(12.0)).children(keys))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(group.title))
        .children(group.shortcuts.iter().map(line))
}

/// The last lines of a long text, because that is where programs explain why they failed.
pub fn text_lines(text: &str) -> Vec<AnyElement> {
    let line_count = text.lines().count();
    let omitted = line_count.saturating_sub(MOST_LINES);
    let note = (omitted > 0).then(|| SharedString::from(format!("({omitted} earlier lines are not shown)")));
    let lines = text.lines().skip(omitted).map(|line| shortened(&printable_line(line.as_bytes())));
    // An empty element would have no height.
    let visible = |line: SharedString| if line.is_empty() { " ".into() } else { line };
    note.into_iter().chain(lines).map(|line| div().child(visible(line)).into_any_element()).collect()
}
