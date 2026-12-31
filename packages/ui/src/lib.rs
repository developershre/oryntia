//! This crate contains all shared UI for the workspace.

use dioxus::prelude::*;

pub mod components;
pub mod icons;

/// Compiled Tailwind CSS + shadcn/ui theme tokens shared across all workspace packages.
pub const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

/// Inline Tailwind CSS + shadcn/ui theme tokens so desktop builds always style frame 1 even without `dx` asset server.
pub const TAILWIND_CSS_TEXT: &str = include_str!("../assets/tailwind.css");

mod hero;
pub use hero::Hero;

mod navbar;
pub use navbar::Navbar;
