# Copyright © 2026 Don-Moahskarton
# SPDX-License-Identifier: MIT

# Slint Markdown widgets

A native WYSIWYG Markdown editor widget for Slint — no WebView, no browser engine.

- `MarkdownEditor` (`src/ui/markdown_editor.slint`): the reusable editor widget, written in
  pure public Slint language. The Markdown source is the single source of truth
  (two-way bound via the `source` property); markup symbols are concealed while typing
  and every block renders styled (headings, emphasis, links, lists, quotes, code fences,
  tables, images, footnotes). Editing is structure-aware (list/quote continuation, table
  cell navigation, byte-exact undo) and goes through pure functions in the core crate.
- `MarkdownEditorWindow` (`src/ui/markdown_editor_window.slint`): a ready-made host window
  embedding the widget with its API forwarded.
- `controller::Controller` (`src/controller.rs`): the Rust-side controller projecting the
  core model into the widget's properties and routing input back into core ops.
- `examples/gallery`: a minimal viewer (`cargo run -p markdown-gallery`) used for manual
  testing during development.

The document/editing/layout core lives in the `i-slint-markdown` crate (`internal/markdown`),
which is pure Rust with zero Slint dependencies and is unit-tested headless
(`cargo test -p i-slint-markdown`).
