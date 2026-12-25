//! Ratatui 终端界面。
//!
//! TUI 只负责交互状态和展示，格式化行为统一复用公开的 Rust engine。

mod app;
mod clipboard;
mod editor;
pub(crate) mod events;
mod terminal;
pub(crate) mod ui;
#[cfg(any(windows, test))]
mod win_input;
mod wrap;

pub use crate::cli;
pub use crate::shared_config as settings;
pub use app::App;
pub use terminal::run;
