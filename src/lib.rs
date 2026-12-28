//! A small git client for the terminal, with an optional window. All repository access goes
//! through the `git` command.

pub mod app;
pub mod cli;
#[cfg(windows)]
pub mod console;
pub mod git;
#[cfg(feature = "gui")]
pub mod gui;
pub mod opening;
pub mod process;
pub mod relative_time;
mod signals;
pub mod syntax;
pub mod terminal;
mod text;
pub mod ui;
#[cfg(feature = "gui")]
mod update;
