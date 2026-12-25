//! Asks which repository to open, when the program was started outside of one.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{Context, Div, Entity, PathPromptOptions, Subscription, Window, div, img, px};
use gpui_component::Disableable;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};

use super::components::{heading, small_text};
use super::icons::{self, icon};
use super::theme::{self, BODY_SIZE, CARD_RADIUS, Palette, TITLE_SIZE};
use crate::git::Repository;
use crate::opening::typed_folder;
use crate::text::printable;

const CARD_WIDTH: f32 = 520.0;
const LOGO_SIZE: f32 = 88.0;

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
            cx.subscribe_in(&folder_input, window, |view, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    view.open_typed_folder(window, cx);
                }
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
        let open = Button::new("open")
            .primary()
            .label("Open")
            .loading(self.is_opening)
            .disabled(self.is_opening)
            .on_click(cx.listener(|view, _, window, cx| view.open_typed_folder(window, cx)));
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w_0().child(Input::new(&self.folder_input)))
            .child(open)
    }

    fn render_problem(&self, palette: &Palette) -> Option<Div> {
        let problem = self.problem.as_ref()?;
        let lines = problem.lines().map(|line| div().child(printable(line)));
        let text = div().flex_1().min_w_0().children(lines);
        Some(
            div()
                .w_full()
                .flex()
                .items_start()
                .gap_2()
                .text_color(palette.error)
                .child(icon(icons::ALERT, 16.0, palette.error))
                .child(text),
        )
    }
}

impl Render for Welcome {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let choose = Button::new("choose")
            .label("Choose a folder…")
            .disabled(self.is_opening)
            .on_click(cx.listener(|view, _, window, cx| view.choose_folder(window, cx)));
        let card = div()
            .w_full()
            .max_w(px(CARD_WIDTH))
            .p_6()
            .gap_4()
            .flex()
            .flex_col()
            .items_center()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .child(img(icons::LOGO).size(px(LOGO_SIZE)).flex_none())
            .child(heading("Which repository do you want to open?", TITLE_SIZE, cx))
            .child(small_text("Any folder inside of it will do.", &palette))
            .child(self.render_folder_line(cx))
            .child(choose)
            .children(self.render_problem(&palette));
        div()
            .id("welcome")
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(palette.ground)
            .text_color(palette.text)
            .text_size(px(BODY_SIZE))
            .child(card)
    }
}
