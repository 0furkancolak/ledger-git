//! Boxes drawn over the window: errors, help, a whole commit message, and the branch list.

use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, SharedString, div, px, relative};
use gpui_component::ActiveTheme;

use super::rows::shortened;
use super::view::MainView;
use crate::app::Dialog;
use crate::text::printable_line;

const WIDTH: f32 = 640.0;
/// Every line is laid out, also those that are scrolled away.
const MOST_LINES: usize = 500;

const HELP: &str = "\
Tab, Shift+Tab: go to the next or previous panel
↑ ↓, PgUp PgDn, g G: select a row, or scroll the diff
← →: scroll the diff sideways

Space, s, u: toggle, stage or unstage the file (in Files) or the marked hunk (in Diff)
n, p: next or previous hunk (in Diff)
c: write a commit message
Ctrl+S or Ctrl+Enter (⌘ on macOS): commit

/ or Ctrl+F (⌘F): search by message, author or commit id
a: show the current branch or all branches
b: switch to another local branch
r: read everything again
Esc: cancel the running work, or leave the search
q, Ctrl+Q (⌘Q), Ctrl+W (⌘W): quit";

impl MainView {
    pub fn render_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (title, content) = match &self.app.dialog {
            // The window has a permanent place for these.
            Dialog::None | Dialog::CommitMessage | Dialog::Search => return None,
            Dialog::Branches(cursor) => ("Switch to a branch", self.render_branch_overlay(*cursor, cx)),
            Dialog::CommitDetails(_) => {
                ("Commit message", self.render_text(self.app.commit_message.as_deref().unwrap_or("Loading…")))
            }
            Dialog::Help(_) => ("Keys", self.render_text(HELP)),
            Dialog::Error { explanation, .. } => ("Error", self.render_text(explanation)),
        };
        let theme = cx.theme();
        let is_error = matches!(self.app.dialog, Dialog::Error { .. });
        let border = if is_error { theme.danger } else { theme.border };
        let card = div()
            .id("overlay-card")
            .occlude()
            .w(px(WIDTH))
            .max_w(relative(0.94))
            .max_h(relative(0.86))
            .min_h(px(140.0))
            .flex()
            .flex_col()
            .rounded(theme.radius)
            .border_1()
            .border_color(border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow_lg()
            .child(div().flex_none().p_2().font_weight(gpui::FontWeight::BOLD).child(title))
            .child(content)
            .child(div().flex_none().p_2().text_color(theme.muted_foreground).child("Esc closes"));
        let backdrop = div()
            .id("overlay")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.overlay)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, window, cx| {
                    view.app.dialog = Dialog::None;
                    view.after_input(window, cx);
                }),
            )
            .child(card.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()));
        Some(backdrop.into_any_element())
    }

    fn render_text(&self, text: &str) -> AnyElement {
        div()
            .id("overlay-text")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.overlay_scroll)
            .px_2()
            .children(text_lines(text))
            .into_any_element()
    }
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
