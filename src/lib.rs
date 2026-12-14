//! ratatheme keeps colour themes in one store and renders each for Rex,
//! Ghostty, Neovim and bat.
//!
//! - [`colour`], [`palette`] and [`theme`] are the model: a theme is 26 named
//!   colours plus the terminal's mapping onto them.
//! - [`store`] reads and writes the theme files; [`config`] says where things live.
//! - [`targets`] renders a theme for each app and applies it.

pub mod application;
pub mod colour;
pub mod config;
pub mod editor;
pub mod files;
pub mod palette;
pub mod preview;
pub mod store;
pub mod style;
pub mod targets;
pub mod theme;
pub mod ui;
