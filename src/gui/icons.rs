//! The icons, which are part of the program. They come from Lucide, see `assets/icons/LICENSE`.

use std::borrow::Cow;

use gpui::{AssetSource, Hsla, Result, SharedString, prelude::*, px};
use gpui_component::Icon;

/// Declares a constant for each icon, and the list of their files.
macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        $(pub const $name: &str = concat!("icons/", $file, ".svg");)*

        const FILES: &[(&str, &[u8])] = &[
            $(($name, include_bytes!(concat!("../../assets/icons/", $file, ".svg")))),*
        ];
    };
}

icons! {
    ALERT = "circle-alert",
    BACK = "arrow-left",
    BLAME = "file-user",
    BRANCH = "git-branch",
    CHECK = "check",
    CLEAN = "circle-check",
    CLOCK = "clock",
    CLOSE = "x",
    COLLAPSED = "chevron-right",
    COLUMNS = "columns-2",
    COMMIT = "git-commit-horizontal",
    COMPARE = "git-compare",
    COPY = "copy",
    DARK = "moon",
    DIFF = "file-diff",
    DRAFT = "pen-line",
    EXPANDED = "chevron-down",
    FETCH = "cloud-download",
    FILE = "file",
    FILE_HISTORY = "file-clock",
    HISTORY = "history",
    INFO = "info",
    KEYBOARD = "keyboard",
    LIGHT = "sun",
    LOADING = "loader-circle",
    NEW_BRANCH = "git-branch-plus",
    NOT_FOUND = "search-x",
    PLUS = "plus",
    QUIT = "log-out",
    RELOAD = "refresh-cw",
    REMOTE = "cloud",
    SEARCH = "search",
    STASH = "archive",
    STATISTICS = "chart-column",
    TAG = "tag",
    USER = "user",
}

/// The only picture with colours of its own.
pub const LOGO: &str = "logo.svg";
const LOGO_FILE: &[u8] = include_bytes!("../../assets/logo/logo.svg");

/// What `gpui-component` calls the icon of the button that empties an input field.
const CLOSE_OF_COMPONENTS: &str = "icons/close.svg";

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(LOGO_FILE)));
        }
        let path = if path == CLOSE_OF_COMPONENTS { CLOSE } else { path };
        let file = FILES.iter().find(|(name, _)| *name == path);
        Ok(file.map(|(_, content)| Cow::Borrowed(*content)))
    }

    fn list(&self, directory: &str) -> Result<Vec<SharedString>> {
        let names = FILES.iter().map(|(name, _)| *name);
        Ok(names.filter(|name| name.starts_with(directory)).map(SharedString::from).collect())
    }
}

pub fn icon(path: &'static str, size: f32, color: Hsla) -> Icon {
    Icon::empty().path(path).size(px(size)).text_color(color).flex_none()
}
