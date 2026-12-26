//! Asks which repository to open, when the program was started outside of one.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{Context, Div, Entity, FontWeight, PathPromptOptions, Subscription, Window, div, px};
use gpui_component::button::ButtonVariants;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme, Disableable, Sizable};

use super::components::{drag_area, text_button, title, title_bar};
use super::icons::{self, icon};
use super::theme::{self, BODY_SIZE, Palette, SMALL_SIZE};
use crate::git::Repository;
use crate::opening::typed_folder;
use crate::text::printable;

const COLUMN_WIDTH: f32 = 600.0;
const PURPOSE: &str = "ledger-git shows the changes, the history and the branches of a git repository. \
     Choose its folder, or type the path. Any folder inside of it works as well.";
const POSSIBLE: [&str; 3] = [
    "See what changed, and stage whole files, parts of them or single lines.",
    "Commit, create branches and tags, switch branches, and put changes away in a stash.",
    "Search the commits, compare two of them, and see who wrote each line of a file.",
];
const NEVER: [&str; 2] = [
    "It does not push, and it does not change or remove existing commits.",
    "It does not throw your changes away. Git refuses a switch that would overwrite them.",
];
const COMMAND: &str = "ledger-git --gui ~/projects/my-repository";

pub struct Welcome {
    folder_input: Entity<InputState>,
    problem: Option<String>,
    is_opening: bool,
    _subscriptions: Vec<Subscription>,
}

impl Welcome {
    pub fn new(problem: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::follow_system(window, cx);
        let folder_input = cx.new(|cx| InputState::new(window, cx).placeholder("~/projects/my-repository"));
        folder_input.update(cx, |input, cx| input.focus(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&folder_input, window, |view, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => view.open_typed_folder(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
            cx.observe_window_appearance(window, |_, window, cx| {
                theme::follow_system(window, cx);
                cx.notify();
            }),
        ];
        Self { folder_input, problem, is_opening: false, _subscriptions: subscriptions }
    }

    fn open_typed_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::home_dir();
        match typed_folder(&self.folder_input.read(cx).value(), home.as_deref()) {
            Some(folder) => self.open(folder, window, cx),
            None => self.show_problem("Type the path of a folder first, or choose one.".to_owned(), cx),
        }
    }

    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open repository".into()),
        };
        let answer = cx.prompt_for_paths(options);
        cx.spawn_in(window, async move |view, cx| {
            // Without an answer, the dialog was closed together with the window.
            let Ok(answer) = answer.await else { return };
            let shown = view.update_in(cx, |view, window, cx| match answer {
                Ok(folders) => {
                    if let Some(folder) = folders.into_iter().flatten().next() {
                        view.open(folder, window, cx);
                    }
                }
                Err(error) => {
                    view.show_problem(
                        format!(
                            "No folder dialog could be opened. Type the path of the folder instead.\n{error}"
                        ),
                        cx,
                    );
                }
            });
            // Fails only when the window is gone.
            drop(shown);
        })
        .detach();
    }

    /// Git looks for the repository on another thread, so the window never waits.
    fn open(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_opening {
            return;
        }
        self.is_opening = true;
        self.problem = None;
        cx.notify();
        let search = cx.background_spawn(async move { Repository::discover(&folder) });
        cx.spawn_in(window, async move |view, cx| {
            let found = search.await;
            let shown = view.update_in(cx, |view, window, cx| {
                view.is_opening = false;
                match found {
                    Ok(repository) => super::show_repository(repository, window, cx),
                    Err(error) => view.show_problem(error.to_string(), cx),
                }
            });
            // Fails only when the window is gone.
            drop(shown);
        })
        .detach();
    }

    fn show_problem(&mut self, problem: String, cx: &mut Context<Self>) {
        self.problem = Some(problem);
        cx.notify();
    }

    fn render_folder_line(&self, cx: &Context<Self>) -> Div {
        let choose = text_button("choose", "Choose a folder")
            .primary()
            .disabled(self.is_opening)
            .on_click(cx.listener(|view, _, window, cx| view.choose_folder(window, cx)));
        let open = text_button("open", "Open")
            .tooltip("Open the repository at this path")
            .loading(self.is_opening)
            .disabled(self.is_opening || self.folder_input.read(cx).value().trim().is_empty())
            .on_click(cx.listener(|view, _, window, cx| view.open_typed_folder(window, cx)));
        let path = Input::new(&self.folder_input).small().h(px(28.0)).aria_label("Path of the folder");
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(choose)
            .child(div().flex_1().min_w_0().child(path))
            .child(open)
    }

    fn render_problem(&self, palette: &Palette) -> Option<Div> {
        let problem = self.problem.as_ref()?;
        let lines = problem.lines().map(|line| div().child(printable(line)));
        Some(
            div()
                .w_full()
                .flex()
                .items_start()
                .gap(px(8.0))
                .text_color(palette.error)
                .child(icon(icons::ALERT, 16.0, palette.error).mt(px(2.0)))
                .child(div().flex_1().min_w_0().child("This folder was not opened.").children(lines)),
        )
    }
}

fn render_list(heading: &'static str, lines: &[&'static str], palette: &Palette) -> Div {
    let lines = lines.iter().map(|line| div().text_color(palette.muted).child(*line));
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
        .children(lines)
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let command = div()
            .p(px(12.0))
            .border_1()
            .border_color(palette.border)
            .bg(palette.window)
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(SMALL_SIZE))
            .child(COMMAND);
        let column = div()
            .w_full()
            .max_w(px(COLUMN_WIDTH))
            .flex_none()
            .gap(px(16.0))
            .flex()
            .flex_col()
            .child(title("Which repository do you want to open?"))
            .child(div().text_color(palette.muted).child(PURPOSE))
            .child(self.render_folder_line(cx))
            .children(self.render_problem(&palette))
            .child(render_list("What you can do here", &POSSIBLE, &palette))
            .child(render_list("What it never does", &NEVER, &palette))
            .child(render_list("From a terminal", &["This opens a repository right away:"], &palette))
            .child(command);
        let name = div().font_weight(FontWeight::SEMIBOLD).child("ledger-git");
        let page = div()
            .id("welcome")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(16.0))
            .py(px(32.0))
            .flex()
            .flex_col()
            .items_center()
            .bg(palette.panel)
            .child(column);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.window)
            .text_color(palette.text)
            .text_size(px(BODY_SIZE))
            .child(title_bar(window, &palette).child(name).child(drag_area()))
            .child(page)
    }
}
