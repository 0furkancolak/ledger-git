//! The command palette: one field for commands, searches, and the names of new things.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, Entity, MouseButton, ScrollStrategy, SharedString, Window, div, px, relative,
};
use gpui_component::input::{Input, InputEvent, InputState};

use super::components::{key_label, small_text};
use super::icons::{self, icon};
use super::palette::{self, Entry};
use super::rows::{self, Highlight, RowList, shortened};
use super::theme::{CARD_RADIUS, Palette, SECTION_SIZE};
use super::view::MainView;
use crate::text::printable;

const WIDTH: f32 = 620.0;
const ENTRY_ROW: f32 = 36.0;
const MOST_ROWS: usize = 9;

/// Something that only the user can name.
#[derive(Clone)]
pub enum Question {
    BranchName { commit: String },
    TagName { commit: String },
    StashMessage,
}

#[derive(Clone)]
enum Mode {
    Commands,
    Search,
    Ask(Question),
}

pub struct OpenPalette {
    mode: Mode,
    entries: Vec<Entry>,
    selected: usize,
    list: RowList,
}

impl MainView {
    pub fn open_commands(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_palette(Mode::Commands, "Type a command, a branch, a tag or a search", text, window, cx);
    }

    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.app.query().unwrap_or_default().to_owned();
        self.open_palette(Mode::Search, "Message, author or commit id, and filters", &query, window, cx);
    }

    pub fn ask(&mut self, question: Question, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = match question {
            Question::BranchName { .. } => "Name of the new branch",
            Question::TagName { .. } => "Name of the new tag",
            Question::StashMessage => "Describe the changes (optional)",
        };
        self.open_palette(Mode::Ask(question), placeholder, "", window, cx);
    }

    fn open_palette(
        &mut self,
        mode: Mode,
        placeholder: &'static str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette = Some(OpenPalette { mode, entries: Vec::new(), selected: 0, list: RowList::new() });
        let text = SharedString::from(text.to_owned());
        self.palette_input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        self.update_entries(cx);
    }

    /// Continues the search text with the start of a filter.
    pub fn add_filter(&mut self, start: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.palette_input.read(cx).value();
        let text = format!("{}{}{start}", text.trim_end(), if text.trim().is_empty() { "" } else { " " });
        self.open_palette(Mode::Search, "Message, author or commit id, and filters", &text, window, cx);
    }

    fn update_entries(&mut self, cx: &mut Context<Self>) {
        let text = self.palette_input.read(cx).value();
        let entries = match self.palette.as_ref().map(|palette| &palette.mode) {
            Some(Mode::Commands) => palette::matching(palette::entries(&self.app, &self.pages), &text),
            Some(Mode::Search) => palette::filter_entries(),
            Some(Mode::Ask(_)) | None => Vec::new(),
        };
        if let Some(palette) = &mut self.palette {
            palette.entries = entries;
            palette.selected = 0;
            palette.list.scroll_to_start();
        }
        cx.notify();
    }

    pub fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn on_palette_event(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => self.update_entries(cx),
            InputEvent::PressEnter { .. } => {
                let text = input.read(cx).value();
                self.confirm_palette(&text, window, cx);
            }
            _ => {}
        }
    }

    fn confirm_palette(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(palette) = &self.palette else { return };
        match palette.mode.clone() {
            Mode::Commands => {
                if let Some(entry) = palette.entries.get(palette.selected) {
                    self.run_command(entry.command.clone(), window, cx);
                }
            }
            Mode::Search => {
                self.close_palette(window, cx);
                self.search_for(text, window, cx);
            }
            Mode::Ask(question) => {
                self.close_palette(window, cx);
                self.answer(&question, text, window, cx);
            }
        }
    }

    pub fn select_next_entry(&mut self, cx: &mut Context<Self>) {
        self.move_entry(1, cx);
    }

    pub fn select_previous_entry(&mut self, cx: &mut Context<Self>) {
        let last = self.palette.as_ref().map_or(0, |palette| palette.entries.len().saturating_sub(1));
        self.move_entry(last, cx);
    }

    /// Goes on at the other end behind the last entry.
    fn move_entry(&mut self, step: usize, cx: &mut Context<Self>) {
        if let Some(palette) = self.palette.as_mut().filter(|palette| !palette.entries.is_empty()) {
            palette.selected = (palette.selected + step) % palette.entries.len();
            palette.list.scroll.scroll_to_item(palette.selected, ScrollStrategy::Center);
        }
        cx.notify();
    }

    pub fn render_palette(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let open = self.palette.as_ref()?;
        let palette = Palette::of(cx);
        let (path, confirm) = match open.mode {
            Mode::Commands => (icons::SEARCH, "Run"),
            Mode::Search => (icons::SEARCH, "Search"),
            Mode::Ask(Question::BranchName { .. }) => (icons::NEW_BRANCH, "Create"),
            Mode::Ask(Question::TagName { .. }) => (icons::TAG, "Create"),
            Mode::Ask(Question::StashMessage) => (icons::STASH, "Stash"),
        };
        let field = div()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .h(px(52.0))
            .child(icon(path, 16.0, palette.accent))
            .child(
                Input::new(&self.palette_input).appearance(false).text_size(px(SECTION_SIZE + 1.0)).flex_1(),
            )
            .child(small_text(confirm, &palette).flex_none())
            .child(key_label("Enter", &palette));
        let card = div()
            .id("palette")
            .key_context("Palette")
            .occlude()
            .w(px(WIDTH))
            .max_w(relative(0.94))
            .max_h(relative(0.86))
            .mt(px(64.0))
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .shadow_lg()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(field)
            .children(self.render_question_hint(&open.mode, &palette))
            .children((!open.entries.is_empty()).then(|| self.render_entries(open, cx)));
        Some(
            div()
                .id("palette-background")
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .bg(gpui::black().opacity(0.25))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|view, _, window, cx| view.close_palette(window, cx)),
                )
                .child(card)
                .into_any_element(),
        )
    }

    fn render_question_hint(&self, mode: &Mode, palette: &Palette) -> Option<Div> {
        let short = |id: &str| id.chars().take(8).collect::<String>();
        let hint = match mode {
            Mode::Commands | Mode::Search => return None,
            Mode::Ask(Question::BranchName { commit }) => {
                format!("Starts at {} and becomes the current branch.", short(commit))
            }
            Mode::Ask(Question::TagName { commit }) => format!("Names the commit {}.", short(commit)),
            Mode::Ask(Question::StashMessage) => {
                "All uncommitted changes are put away, new files too. You can apply them again later."
                    .to_owned()
            }
        };
        Some(div().px_4().pb_4().child(small_text(printable(&hint), palette).whitespace_normal()))
    }

    fn render_entries(&self, open: &OpenPalette, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let count = open.entries.len();
        let list =
            open.list.list("palette-entries", count, cx, |view, index, cx| view.render_entry(index, cx));
        let height = count.min(MOST_ROWS) as f32 * ENTRY_ROW;
        div()
            .flex()
            .flex_col()
            .flex_initial()
            .min_h_0()
            .h(px(height + 16.0))
            .py_2()
            .border_t_1()
            .border_color(palette.border)
            .child(open.list.scrollable(list))
    }

    fn render_entry(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let open = self.palette.as_ref()?;
        let entry = open.entries.get(index)?;
        let palette = Palette::of(cx);
        let command = entry.command.clone();
        // A search starts with what was typed; its entries only help to write it.
        let is_selected = open.selected == index && matches!(open.mode, Mode::Commands);
        let row = rows::row(("entry", index), Highlight::new(is_selected, true), &palette)
            .gap_3()
            .child(icon(entry.icon, 15.0, if is_selected { palette.accent } else { palette.secondary }))
            .child(div().flex_1().min_w_0().truncate().child(shortened(&entry.title)))
            .children((!entry.hint.is_empty()).then(|| {
                let is_key = entry.hint.chars().count() <= 3;
                match is_key {
                    true => key_label(entry.hint.clone(), &palette),
                    false => small_text(shortened(&entry.hint), &palette).flex_none().max_w(relative(0.45)),
                }
            }))
            .on_click(cx.listener(move |view, _, window, cx| {
                view.run_command(command.clone(), window, cx);
            }));
        Some(rows::in_list(row, ENTRY_ROW))
    }
}
