// Copyright © 2026 Don-Moahskarton
// SPDX-License-Identifier: MIT

//! A native WYSIWYG Markdown editor widget for Slint.
//!
//! - [`MarkdownEditor`] is the reusable widget (pure public Slint language).
//! - [`MarkdownEditorWindow`] is a ready-made host window embedding it.
//! - [`controller::Controller`] is the Rust-side controller driving the widget
//!   from the [`i_slint_markdown`] core crate.

slint::include_modules!();

pub mod controller;
