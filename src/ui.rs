//! Draws the application state. Only visible rows are built, so long lists stay cheap.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::app::files::{DiffView, FileEntry, Files};
use crate::app::history::{History, Paging};
use crate::app::{App, Dialog, Panel, Scope};
use crate::git::ChangeKind;
use crate::git::diff::{Comparison, DiffLine, LineKind};
use crate::git::history::Commit;
use crate::text::{printable, printable_path};

mod dialogs;

const KEY_HELP: &str = "Tab panel  ↑↓ move  Space stage  c commit  / search  ? help  Esc cancel";
const QUIT_HELP: &str = "  q quit";

pub fn draw(frame: &mut Frame, app: &mut App) {
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(frame.area());
    let [lists, diff] =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).areas(body);
    let [history, files] =
        Layout::vertical([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(lists);

    draw_history(frame, history, app);
    let selected_file = app.files.selected().map(|entry| printable_path(&entry.change.path));
    draw_files(frame, files, &mut app.files, app.focus);
    draw_diff(frame, diff, &mut app.diff, selected_file, app.focus);
    draw_footer(frame, footer, app);

    match &mut app.dialog {
        Dialog::None => {}
        Dialog::CommitMessage => dialogs::draw_commit_message(frame, &app.message),
        Dialog::Search => dialogs::draw_search(frame, &app.search_input),
        Dialog::Branches(cursor) => dialogs::draw_branches(frame, &app.snapshot.refs, cursor),
        Dialog::CommitDetails(scroll) => {
            dialogs::draw_commit_details(
                frame,
                app.history.selected_commit(),
                app.commit_message.as_deref(),
                scroll,
            );
        }
        Dialog::Help(scroll) => dialogs::draw_help(frame, scroll),
        Dialog::Error { explanation, scroll } => dialogs::draw_error(frame, explanation, scroll),
    }
}

/// Draws a titled border that shows whether the panel has the focus.
fn draw_panel(frame: &mut Frame, area: Rect, title: String, is_focused: bool) -> Rect {
    let style = if is_focused { Style::new().fg(Color::Cyan).bold() } else { Style::new().dim() };
    let block = Block::bordered().title(format!(" {title} ")).border_style(style);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

fn draw_history(frame: &mut Frame, area: Rect, app: &mut App) {
    let inner = draw_panel(frame, area, history_title(app), app.focus == Panel::History);
    let change_count = app.snapshot.tree.change_count();
    let history = &mut app.history;
    let rows = history.cursor.visible_rows(inner.height.into(), history.row_count());
    let selected = history.cursor.selected();
    let lines = rows.map(|row| {
        let line = match row.checked_sub(1) {
            None => Line::from(format!("Uncommitted changes ({change_count})")).bold(),
            Some(index) => commit_line(&history.commits[index]),
        };
        highlight(line, row == selected, app.focus == Panel::History)
    });
    frame.render_widget(Paragraph::new(lines.collect::<Vec<_>>()), inner);
    draw_loaded_count(frame, area, history);
}

fn history_title(app: &App) -> String {
    let directory = printable_path(app.repository_root().file_name().unwrap_or_default().as_ref());
    let mut title = format!("{directory} ({})", printable(app.branch_label()));
    if let Some(distance) = app.snapshot.tree.distance {
        title.push_str(&format!(" ↑{} ↓{}", distance.ahead, distance.behind));
    }
    if app.scope == Scope::AllBranches {
        title.push_str(", all branches");
    }
    if let Some(query) = app.query() {
        title.push_str(&format!(", search: {}", printable(query)));
    }
    title
}

/// Shows on the lower border how many commits are loaded, and whether there are more.
fn draw_loaded_count(frame: &mut Frame, area: Rect, history: &History) {
    let Some(border) = area.rows().next_back().filter(|_| area.height > 1 && area.width > 2) else { return };
    let suffix = match history.paging {
        Paging::MoreToLoad | Paging::Outdated => "+",
        Paging::AllLoaded => "",
        Paging::Stopped => "+ (stopped, r reloads)",
    };
    let count = history.commits.len();
    let unit = if count == 1 { "commit" } else { "commits" };
    let count = Line::from(format!(" {count}{suffix} {unit} ")).dim().right_aligned();
    frame.render_widget(count, Rect { x: border.x + 1, width: border.width - 2, ..border });
}

fn commit_line(commit: &Commit) -> Line<'static> {
    let mut spans = vec![Span::from(format!("{} ", commit.short_id)).yellow()];
    if !commit.refs.is_empty() {
        spans.push(Span::from(format!("({}) ", printable(&commit.refs))).green());
    }
    spans.push(Span::from(printable(&commit.subject)));
    spans.push(Span::from(format!("  {}, {}", printable(&commit.author), commit.date)).dim());
    Line::from(spans)
}

fn draw_files(frame: &mut Frame, area: Rect, files: &mut Files, focus: Panel) {
    let title = format!("Files ({})", files.entries.len());
    let inner = draw_panel(frame, area, title, focus == Panel::Files);
    let rows = files.cursor.visible_rows(inner.height.into(), files.entries.len());
    let selected = files.cursor.selected();
    let lines =
        rows.map(|row| highlight(file_line(&files.entries[row]), row == selected, focus == Panel::Files));
    frame.render_widget(Paragraph::new(lines.collect::<Vec<_>>()), inner);
}

fn file_line(entry: &FileEntry) -> Line<'static> {
    let checkbox = match entry.comparison {
        Comparison::IndexToWorkTree => "[ ] ",
        Comparison::HeadToIndex => "[x] ",
        Comparison::Commit { .. } | Comparison::Between { .. } => "",
    };
    let mut path = printable_path(&entry.change.path);
    if let Some(original) = &entry.change.original_path {
        path.push_str(&format!(" (from {})", printable_path(original)));
    }
    Line::from(vec![
        Span::from(checkbox),
        Span::from(entry.change.kind.letter()).fg(kind_color(entry.change.kind)).bold(),
        Span::from(format!(" {path}")),
    ])
}

fn kind_color(kind: ChangeKind) -> Color {
    match kind {
        ChangeKind::Added | ChangeKind::Untracked => Color::Green,
        ChangeKind::Modified | ChangeKind::SubmoduleContent => Color::Yellow,
        ChangeKind::Deleted => Color::Red,
        ChangeKind::Renamed | ChangeKind::Copied => Color::Blue,
        ChangeKind::TypeChanged => Color::Magenta,
        ChangeKind::Conflicted => Color::LightRed,
    }
}

fn draw_diff(frame: &mut Frame, area: Rect, diff: &mut DiffView, file: Option<String>, focus: Panel) {
    let title = file.as_deref().unwrap_or("Diff").to_owned();
    let inner = draw_panel(frame, area, title, focus == Panel::Diff);
    let selected_line = diff.selected_hunk_line().filter(|_| focus == Panel::Diff);
    match &diff.content {
        Some(content) => {
            let rows = diff.scroll.visible_rows(inner.height.into(), content.lines.len());
            let visible: Vec<_> = rows
                .map(|row| {
                    let line = diff_line(&content.lines[row], diff.first_column, inner.width);
                    highlight(line, Some(row) == selected_line, true)
                })
                .collect();
            frame.render_widget(Paragraph::new(visible), inner);
        }
        None if file.is_some() => frame.render_widget(Line::from("Loading…").dim(), inner),
        None => frame.render_widget(Line::from("No file selected").dim(), inner),
    }
}

fn diff_line(line: &DiffLine, first_column: usize, width: u16) -> Line<'static> {
    let style = match line.kind {
        LineKind::Header => Style::new().bold(),
        LineKind::Hunk => Style::new().fg(Color::Cyan),
        LineKind::Context => Style::new(),
        LineKind::Added => Style::new().fg(Color::Green),
        LineKind::Removed => Style::new().fg(Color::Red),
        LineKind::ConflictMarker => Style::new().fg(Color::Yellow).bold(),
        LineKind::Note => Style::new().add_modifier(Modifier::DIM | Modifier::ITALIC),
    };
    let visible: String = line.text.chars().skip(first_column).take(width.into()).collect();
    Line::styled(visible, style)
}

/// The selected row stays recognisable in a panel without the focus.
fn highlight(line: Line<'static>, is_selected: bool, is_focused: bool) -> Line<'static> {
    match (is_selected, is_focused) {
        (true, true) => line.reversed(),
        (true, false) => line.underlined(),
        (false, _) => line,
    }
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    // The way out stays visible however little room the rest leaves.
    let quit = Line::from(QUIT_HELP).dim();
    let [area, quit_area] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(quit.width() as u16)]).areas(area);
    frame.render_widget(quit, quit_area);

    let activity = if app.is_busy() { "… " } else { "" };
    let mut spans = vec![Span::from(activity)];
    if !app.notice.is_empty() {
        spans.push(Span::from(format!("{}  ", printable(&app.notice))).yellow());
    }
    spans.push(Span::from(KEY_HELP).dim());
    frame.render_widget(Line::from(spans), area);
}
