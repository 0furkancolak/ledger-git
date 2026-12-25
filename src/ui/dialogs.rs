//! Windows drawn over the panels.

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Position, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use crate::app::cursor::{Cursor, Scroll};
use crate::app::message::MessageEditor;
use crate::git::branches::Refs;
use crate::git::history::Commit;
use crate::text::{printable, printable_line};

const WIDTH: u16 = 76;
const MESSAGE_HEIGHT: u16 = 12;
const TEXT_HEIGHT: u16 = 24;
const SEARCH_HEIGHT: u16 = 3;
const TEXT_KEYS: &str = " ↑↓ scroll  Any other key closes ";

const HELP: &str = "\
Tab, Shift+Tab     Go to the next or previous panel
↑ ↓, j k           Select a row, or scroll the diff
PgUp PgDn, g G     Move by a page, or to the first or last row
← →, h l           Scroll the diff sideways

Space, s, u        Files panel: toggle, stage or unstage the file
Space, s, u        Diff panel: toggle, stage or unstage the marked hunk
n, p               Diff panel: next or previous hunk
c                  Write a commit message, Ctrl+S commits

/                  Search by message, author or commit id. Filters can be added:
                   author:ada since:2026-01-31 until:30d file:src/a.rs code:text
a                  Show the current branch or all branches
m                  Show the whole message of the selected commit
b                  Switch to another local branch
f                  Fetch from the remote repositories
r                  Read everything again
Esc                Cancel the running work, or leave the search
q, Ctrl+C          Quit";

pub fn draw_commit_message(frame: &mut Frame, message: &MessageEditor) {
    let inner =
        draw_window(frame, " Commit message ", " Ctrl+S commit  Esc close ", Color::Cyan, MESSAGE_HEIGHT);
    let (cursor_row, before_cursor) = message.cursor_position();
    let cursor_column = Line::from(printable_line(before_cursor.as_bytes())).width() as u16;

    let first_row = (cursor_row as u16).saturating_add(1).saturating_sub(inner.height);
    let first_column = (cursor_column + 1).saturating_sub(inner.width);
    let lines: Vec<_> =
        message.text().split('\n').map(|line| Line::from(printable_line(line.as_bytes()))).collect();
    frame.render_widget(Paragraph::new(lines).scroll((first_row, first_column)), inner);

    if !inner.is_empty() {
        let row = cursor_row as u16 - first_row;
        frame.set_cursor_position(Position::new(inner.x + cursor_column - first_column, inner.y + row));
    }
}

pub fn draw_search(frame: &mut Frame, input: &MessageEditor) {
    let title = " Search messages, authors and commit ids ";
    let inner = draw_window(frame, title, " Enter search  Esc close ", Color::Cyan, SEARCH_HEIGHT);
    let (_, before_cursor) = input.cursor_position();
    let cursor_column = Line::from(before_cursor).width() as u16;
    let first_column = (cursor_column + 1).saturating_sub(inner.width);
    frame.render_widget(Paragraph::new(input.text()).scroll((0, first_column)), inner);
    if !inner.is_empty() {
        frame.set_cursor_position(Position::new(inner.x + cursor_column - first_column, inner.y));
    }
}

pub fn draw_branches(frame: &mut Frame, refs: &Refs, cursor: &mut Cursor) {
    let keys = " Enter switch  Esc close ";
    let inner = draw_window(frame, " Branches ", keys, Color::Cyan, TEXT_HEIGHT);
    let branches: Vec<_> = refs.local_branches().collect();
    if branches.is_empty() {
        frame.render_widget(Line::from("There are no branches yet").dim(), inner);
        return;
    }
    let rows = cursor.visible_rows(inner.height.into(), branches.len());
    let lines = rows.map(|row| {
        let mark = if branches[row].is_current { "* " } else { "  " };
        let line = Line::from(format!("{mark}{}", printable(&branches[row].name)));
        if row == cursor.selected() { line.reversed() } else { line }
    });
    frame.render_widget(Paragraph::new(lines.collect::<Vec<_>>()), inner);
}

pub fn draw_commit_details(
    frame: &mut Frame,
    commit: Option<&Commit>,
    message: Option<&str>,
    scroll: &mut Scroll,
) {
    let Some(commit) = commit else { return };
    let message = message.unwrap_or("Loading…");
    let text = format!("commit {}\nAuthor: {}\nDate: {}\n\n{message}", commit.id, commit.author, commit.date);
    draw_text(frame, " Commit ", Color::Cyan, &text, scroll);
}

pub fn draw_help(frame: &mut Frame, scroll: &mut Scroll) {
    draw_text(frame, " Keys ", Color::Cyan, HELP, scroll);
}

pub fn draw_error(frame: &mut Frame, explanation: &str, scroll: &mut Scroll) {
    draw_text(frame, " Error ", Color::Red, explanation, scroll);
}

fn draw_text(frame: &mut Frame, title: &str, color: Color, text: &str, scroll: &mut Scroll) {
    let inner = draw_window(frame, title, TEXT_KEYS, color, TEXT_HEIGHT);
    let rows: Vec<String> =
        text.lines().flat_map(|line| wrapped(&printable_line(line.as_bytes()), inner.width.into())).collect();
    let visible = scroll.visible_rows(inner.height.into(), rows.len());
    let lines: Vec<_> = rows[visible].iter().map(|row| Line::from(row.as_str())).collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Breaks a line into rows itself, because scrolling needs to know how many there are.
fn wrapped(line: &str, width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut row_width = 0;
    for character in line.chars() {
        let character_width = Span::from(character.to_string()).width();
        if row_width + character_width > width && row_width > 0 {
            rows.push(std::mem::take(&mut row));
            row_width = 0;
        }
        row_width += character_width;
        row.push(character);
    }
    rows.push(row);
    rows
}

fn draw_window(frame: &mut Frame, title: &str, keys: &str, color: Color, height: u16) -> Rect {
    let [row] = Layout::vertical([Constraint::Max(height)]).flex(Flex::Center).areas(frame.area());
    let [area] = Layout::horizontal([Constraint::Max(WIDTH)]).flex(Flex::Center).areas(row);
    let block = Block::bordered()
        .title(title.to_owned().bold())
        .title_bottom(keys.to_owned())
        .border_style(Style::new().fg(color));
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    inner
}
