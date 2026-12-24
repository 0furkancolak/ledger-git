//! Windows drawn over the panels.

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Position, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use crate::app::cursor::Scroll;
use crate::app::message::MessageEditor;
use crate::text::printable_line;

const WIDTH: u16 = 76;
const MESSAGE_HEIGHT: u16 = 12;
const ERROR_HEIGHT: u16 = 16;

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

pub fn draw_error(frame: &mut Frame, explanation: &str, scroll: &mut Scroll) {
    let keys = " ↑↓ scroll  Any other key closes ";
    let inner = draw_window(frame, " Error ", keys, Color::Red, ERROR_HEIGHT);
    let rows: Vec<String> = explanation
        .lines()
        .flat_map(|line| wrapped(&printable_line(line.as_bytes()), inner.width.into()))
        .collect();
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
