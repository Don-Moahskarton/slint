# FAQ — standing integration questions

Answers to the three questions asked about this codebase. Each answer names
the exact seam in the code where the feature would hook in.

## 1. Is theming easy? Can the entire appearance and font be changed in use?

Yes — two levels, both already exercised:

- **Widget properties (the upstream-PR seam).** `MarkdownEditor` exposes
  `theme: MdTheme`, `dark: bool`, `font-size: float`, `font-family: string`,
  `mono-font-family: string` as public properties
  (`ui/widgets/markdown_editor.slint`). `MdTheme` is a plain struct of
  brushes (page/canvas/text/heading/link/code/fence/grid/quote/callout/
  toolbar/tooltip/selection/caret…) with built-in light and dark presets.
  Switching `dark` / `theme` at runtime re-themes the whole surface — the
  toolbar button does exactly that live.
- **Config file (bench host).** `theme.conf` next to the exe overrides any
  `MdTheme` field plus base font size/families; see `theme.example.conf`
  for the full key list. Parsing lives in `src/app_wiring.rs`
  (`apply_theme_conf_file`) and is pure bench-side host code — an
  integrator would do the same against the widget's public properties.
  Colors accept `#rgb/#rrggbb/#rrggbbaa` and the 16 CSS base names.

Because every style decision flows through `MdTheme` + the two font
properties, a new theme (e.g. a high-contrast or branded theme) is a data
change, not a code change. Per-element Markdown styling (heading sizes,
code background, callout accents) is likewise theme-driven; see
`MdTheme` in `ui/widgets/markdown_editor.slint`.

## 2. Is it easy to integrate the system spellchecker?

Feasible, not yet wired (documented non-goal so far). The architecture makes
it a view-layer-only addition:

- The core (`core/`) is Slint-free and knows nothing about spelling; it
  would stay untouched. Spell data (misspelled ranges) is a pure
  `Vec<Range<usize>>` computed per block from the block's *visible* text.
- On Windows the system checker is WinRT
  `Windows.Globalization.ISpellChecker` (SpellCheckerFactory). The
  `windows` crate (0.62) is already in the project-local offline registry
  cache, so the build stays offline: add `windows = { version = "0.62",
  features = ["WinRT_Globalization"] }` to the bench crate only.
- Hook points: `src/editor_view.rs::reproject()` already iterates blocks
  and owns the paint model — a `spell_ranges: Vec<Range<usize>>` property on
  the widget would be painted as wavy underlines (a `MdDeco` of a new kind
  "squiggle", or per-word bg + a `Path` squiggle) exactly like the existing
  selection/caret decos. Right-click on a misspelled word can reuse the
  existing context-menu plumbing (`ctx`/`ctxact` in `src/bin/drive.rs`,
  `src/editor_view.rs` ctx menu) to offer suggestions from
  `ISpellChecker::Suggest`.
- Debounce: recompute ranges only when a block's text hash changes — the
  layout cache (`LayoutEngine::cache`, keyed by content) already gives you
  that invalidation for free.

macOS would use `NSSpellChecker` via `objc2`/`objc2-foundation` (not in the
offline cache — would need one network fetch); Linux `enchant`. All three
sit behind one `fn spell_ranges(src: &str) -> Vec<Range<usize>>` trait in
the host crate.

## 3. How easy is it to add Markdown extensions with special formatting (e.g. a quote block with a special prefix -> a special stylized widget)?

Easy — callouts are the working template. The pipeline is:

1. **Detect at parse time** in `core/src/model.rs`: `detect_callout(src,
   block)` recognizes `> [!NOTE]`-style first lines and returns a
   `CalloutKind`. Any new extension is one more detector function called
   from the same place (block-level) or from the inline pass (span-level).
2. **Conceal the syntax** in the display: the marker/prefix bytes go into
   `all_conceal_ranges`, so the WYSIWYG view never shows them — the single
   surface is preserved by construction.
3. **Style/widget in the view**: `src/editor_view.rs::paint_block` already
   paints a colored band + bold label for callouts
   (`BlockKind` match arm + `callout_band_h`); a new extension adds one
   match arm and/or emits extra `MdDeco`/`MdBtn` entries (buttons get
   click payloads for free, e.g. the table row/col controls).
4. **Editing ops stay source-first**: any op on the extension is a pure
   `(source, selection, op) -> (source, selection)` function in
   `core/src/ops.rs` with unit tests — e.g. `toggle_task_check` for task
   lists is the model to copy for "toggle callout kind".

Concrete recipe for a new block extension: add a `BlockKind` variant (or a
detector + `CalloutKind`-like enum), conceal its prefix in
`all_conceal_ranges`, paint its chrome in `paint_block`, add ops in `ops.rs`
with tests, and a toolbar action in `ui/widgets/markdown_editor.slint`.
For an inline extension: a `MarkerKind` + `conceal_ranges` entry + a
`Style` flag painted in the run loop — the `<u>` underline / `<span
style="color">` support added in round 5 is exactly that shape.
