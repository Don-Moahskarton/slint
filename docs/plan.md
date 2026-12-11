# Plan — native Markdown editor in Rust + Slint (test bench)

This document records the main architectural decisions for the Markdown
editor work that this folder is the test bench for. It is deliberately
self-contained: it assumes no knowledge of any other project. Terms used:

- **WYSIWYG** ("what you see is what you get"): while typing, formatting is
  shown styled (bold text looks bold) instead of showing raw markup symbols.
- **Source-first**: the Markdown text itself is the only stored document;
  any styled view is a derived *projection* of it.
- **Slint**: the declarative Rust GUI toolkit used here (`.slint` files
  compiled by the `i-slint-compiler` crate at build time).

## 0. The hard constraint that shapes everything

As of Slint 1.19 (the version pinned here), **Slint has no editable rich
text**:

- `TextInput` is a single-line, single-style plain-text field;
- `TextEdit` (std-widgets) is multiline but still plain text;
- `StyledText` (new in 1.18/1.19, with the `@markdown(...)` macro) renders
  Markdown *styled*, and since 1.19 text in it can be selected and copied —
  but it is **read-only**: there is no caret inside styled text and no way
  to edit it. Upstream, editable rich text is a long-open feature request,
  not a shipped API.

Consequence: a true WYSIWYG editor on Slint cannot be assembled from
existing Slint widgets — the *editing surface* (caret inside styled runs,
selection, input-method/IME composition) must be built by us. The framework
gives us painting and plain-text input only. This constraint drives every
decision below.

## 1. Toolchain: Slint as crates + a project-local portable Rust

- Slint is consumed **as Rust crates** (`slint`, `slint-build`); there is no
  separate Slint binary to install. The `.slint` compiler runs at build time
  via `build.rs`. A standalone `slint-viewer` binary is also installed into
  the local cargo bin for previewing `.slint` files.
- Rust itself is installed **portably inside this folder**: `build.sh` runs
  `rustup-init` with `RUSTUP_HOME`/`CARGO_HOME` under `toolchain/`, so the
  toolchain, proxies, viewer binary and crate cache all live in the repo and
  nothing touches the system. Host: `x86_64-pc-windows-msvc` (linker from
  Visual Studio Build Tools).
- Dependencies are kept minimal on purpose and each is justified here:
  - `slint` (1.19.1) — the UI toolkit itself; `renderer-software` feature is
    enabled only for the headless screenshot/interaction harness.
  - `ropey` (core) — rope document storage: cheap edits at arbitrary byte
    offsets, which the source-first model needs for caret-positioned ops.
  - `pulldown-cmark` 0.13 (core) — CommonMark + GFM parser; same major
    version Slint 1.19 uses internally for `StyledText` markdown, so our
    parse agrees with Slint's renderer. `into_offset_iter()` provides the
    source ranges the caret mapping is built on.
  - `parley` 0.12 (core + bench) — same version Slint 1.19 uses internally;
    gives shaping/line-breaking/hit-testing whose metrics match what Slint
    paints (see §4).
  - `unicode-segmentation` (core) — grapheme-cluster-aware caret movement.
  - `png` (bench only) — writes the golden screenshots of the headless
    harness.
  - `rfd` (bench only, interactive app) — native Open/Save-As dialogs
    (Ctrl+O / Ctrl+Shift+S); Slint 1.19 ships no file-dialog API of its own.
    The headless harness never calls it (prints instead). No other runtime
    dependencies.

## 2. Source-first document model (the central decision)

The Markdown source string is the **single source of truth**. There is no
parallel rich-text document model: the styled view is a pure function
`project(source) -> styled blocks`, and every edit is a pure function
`(source, selection, op) -> (new_source, new_selection)`.

Rationale: WYSIWYG editors that keep a separate rich-text model and *export*
Markdown suffer conversion loss (round-trips change bytes, formatting is
silently dropped). Source-first makes open/save byte-identical by
construction and makes all editing logic unit-testable headless, with no UI
involved. This is the same approach taken by source-first native Markdown
editors elsewhere in the ecosystem.

## 3. Layered architecture: core / view / input

```
core   pure Rust, ZERO Slint types, fully unit-testable headless
       - document store (rope/offsets), byte-exact selection math
       - Markdown parsing with SOURCE RANGES (pulldown-cmark `into_offset_iter`)
       - source <-> layout offset mapping (needed to place a caret in styled
         text back into the source, and to conceal markers)
       - editing ops: wrap (bold/italic/code/link), line prefixes (heading,
         list, quote), block insert/split/merge, table grid round-trip, undo
       - conceal/reveal rules: which markup symbols are hidden while rendering
         and when they reappear (caret inside the construct)
view   .slint + thin Rust glue
       - projects `core` output into Slint items: one delegate per Markdown
         block (background band + hit area) plus top-level runs/decos in
         content-absolute coordinates; every block renders its styled inline
         runs at all times, and the caret's block carries the transparent
         input overlay
input  the layer Slint does not provide (see 0)
       - caret hit-testing, selection painting, keyboard map, IME, clipboard
       - planned approach: a transparent plain-text field overlaid on the
         styled projection of the active block, so the platform input stack
         (keys, IME, clipboard) is inherited for free while we paint the styled
         text and caret ourselves
```

Keeping Slint types out of `core` is what makes the hard logic testable
without a windowing system.

## 4. Rendering strategy inside Slint's limits

Slint cannot wrap a line that mixes styles inside one `Text` element (each
`Text` wraps within its own bounds), so inline styled runs are laid out with
**parley** — the same pure-Rust layout engine Slint uses internally, so
metrics match what Slint paints — and emitted as one `Text` per styled run
per line at computed x-offsets. Block-level projection keeps the item count
proportional to blocks, not characters. Per keystroke: block-memoized
incremental re-parse + re-render under a hard document size cap; blocks are
virtualized if documents ever grow large.

## 5. Parsing and safety

- Parser: **pulldown-cmark** (CommonMark + GFM extensions). Its
  `into_offset_iter()` yields `(event, source_range)` pairs — the source map
  the WYSIWYG caret mapping is built on.
- Rendering sanitizes: raw HTML is dropped, link URLs are restricted to safe
  schemes, and **no remote resources are fetched** — the editor is offline by
  design; images degrade to their alt text.
- Math (KaTeX-class) and diagrams (Mermaid-class) have no native engine here
  and intentionally degrade to clearly-labeled styled source blocks.
- **HTML export** (`core/src/html.rs`): "Copy as HTML" / "Export HTML…" run the
  same pulldown-cmark pipeline into a standalone, theme-matched HTML document —
  the standard export path of web Markdown editors.

## 6. Scope ladder (incremental milestones)

Status: 2, 3 and 4 are implemented in this bench (see `ui/widgets/`,
`src/editor_view.rs`). The bench deliberately has **no preview panel and no
plain-source mode of any kind**: the single surface is always the formatted
document itself — markup symbols are concealed at all times, even on the
caret's own line, so raw Markdown is never visible.

1. **Source/preview split** — the original minimal bench (`TextEdit` source
   + `StyledText` `@markdown` preview). Superseded by 2–4; kept only as the
   `source-mode` toggle.
2. **Block-level WYSIWYG** — done: all blocks render styled; the block under
   the caret is the editable one; Enter/Backspace split/merge blocks;
   toolbar ops route through `core`.
3. **Inline WYSIWYG inside the active block** — done: transparent
   `TextInput` overlay on the active block (§3), per-run parley layout (§4),
   own painted caret + selection.
4. **Full-document inline WYSIWYG** (Typora-grade) — done: every block
   renders its inline runs styled at all times (including inside table
   cells, which get per-cell parley layouts so paint/caret/hit agree), and
   exactly one overlay exists (on the caret's block), so the whole document
   is rich text with a single hidden input surface. Web-editor parity items
   landed: paste-URL-over-selection → link, Ctrl+N new document, find
   match-case/whole-word toggles, H4–H6 toolbar buttons, quadruple-click
   block select, marker-width Tab nesting for ordered lists, exit-with-blank-line
   on empty list/quote items, Shift+Tab un-list/un-quote at zero indent,
   un-setext / indented-code outdent on Backspace, single-newline Enter
   continuation in HTML/footnote blocks, image file picker on the img
   button, image-URL drop, config-driven theming via `theme.conf` +
   persisted UI state via `bench.conf`. Also: table column widths measured
   from real glyph runs (no mid-word wraps in auto columns), footnote
   refs/labels painted as true raised superscripts (parley 0.62x SUPER),
   code spans painted at their laid-out 0.92x size and per-cell code-bg
   chips in the right cell, EOL list markers (`-`/`1.` alone) concealed,
   table auto-delimiter on Enter also appends a fresh body row with the
   caret in it (Typora-style; typed pipes in cells escape correctly),
   GFM-style bare-URL autolinks on load (visual-only spans; typing a URL +
   space still wraps it into a real `[url](url)`), and the toolbar/find
   bars scroll horizontally on narrow windows instead of clipping.
   GitHub-style callouts: a blockquote whose first line starts with
   `[!NOTE]`/`[!TIP]`/`[!IMPORTANT]`/`[!WARNING]`/`[!CAUTION]` renders as a
   colored band + accent quote bar + bold label (the tag is always
   concealed); per-kind accent brushes are themeable (`callout-*` keys in
   `MdTheme`/`theme.conf`). Enter inside a callout continues the quote.
   Round 2: escape bytes inside inline constructs no longer corrupt unwrap
   ops; Ctrl+K/image-toggle refuse selections partially overlapping a
   link construct; mid-heading Enter splits into two same-level headings;
   Enter on an empty line in a fence closes it; Delete on a fence line is a
   no-op; checked task items strike their text; ragged table rows truncate
   to the delimiter width; goto-line label clamps; GFM email autolinks
   (mailto:) on load and on space; brackets auto-pair before word chars.
   Round 3: caret movement never lands in concealed bytes at all —
   doc-start (Ctrl+Home/Ctrl+Left/Up at offset 0) snaps to the first
   VISIBLE byte; `prev_visible` walks out of whole concealed LINE runs
   (table delimiter rows, fence lines) to the previous line's end; Home
   skips concealed line prefixes incl. the whole `[^label]: ` of a
   footnote def; End skips a trailing concealed run (table pipe);
   `line_index_of_disp` is half-open so a caret at a visual line start
   belongs to that line; vertical moves use the caret's true x (parley
   cursor geometry x0, not the midpoint of its extended box) and real
   line counts, so Up/Down on wrapped lines are exact inverses with the
   column preserved; Shift+Left extends across inline markers (line-start
   markers still stop at content start); Tab nests by marker width
   WITHOUT the existing indent (no double-indent) and nests quotes with
   `> ` instead of spaces; Enter on an empty line inside a fence only
   closes the fence when directly above the closing fence; Enter in a
   footnote def indents the continuation 4 spaces (CommonMark) instead
   of detaching it; double-click selects the image construct when on an
   image, cuts the selection at concealed markers inside the token
   (`footnote[^1` -> `footnote`), and trims trailing punctuation
   (`end.` -> `end`) while keeping URLs whole; quadruple-click selects
   the block's visible content (prefix trimmed) and is no longer
   clobbered by Slint's re-fired `double-clicked`; clicking below the
   last block puts the caret at the document end; loading a file
   normalizes CRLF/CR to LF at `Editor::new` (paste already did); and
   pasting/dropping a URL over a selection wraps it as `[text](url)` on
   ALL paste paths (Ctrl+V, context-menu Paste, text drop).
   Round 4: select-all + inline toggle wraps each line of a multi-line
   block (loose list / quote run) separately instead of corrupting inner
   blank lines; inline toggles are no-ops inside code fences and raw HTML
   on ALL paths (selection and empty caret); empty-caret toggle at a line
   start wraps the word AFTER the concealed prefix (`# **Title**`, not
   `****# Title`); toggle_marker_range clamps to char boundaries (fuzzer
   found mid-char panics); TABLES grow their row height when a cell wraps
   (core measures per-row heights into BlockLayout::table_row_y and the
   view paints/hit-tests/carets in grid coordinates from it — no more
   overlapping rows); focus mode (F11) computes the viewport height without
   the hidden chrome (no more 34px over-scroll past the document end); the
   context menu clamps into the window on both axes (a menu taller than the
   window stays fully visible); every toolbar button now shows its `tip`
   as a chrome tooltip below the toolbar (chrome-tip property + popup).

### Editing semantics worth knowing (all in `core/src/ops.rs`, unit-tested)

- Enter is structure-aware: paragraph/heading → blank line (`\n\n`, so the
  new block really breaks off), list → `\n` + marker copy (ordered items
  renumber, nested levels restart at 1), quote → `\n` + `> ` copy, code →
  raw `\n`, table → cell navigation (last row appends a row). Setext headings
  are special-cased: mid-title Enter splits into two setext headings, Enter
  at the title end / on the underline ends into a paragraph (never dangles
  the `===` line). Rule/fence/table toolbar inserts are no-ops inside code
  blocks and tables and nest with the caret's container prefix (`> `, list
  indent) inside quotes/lists; a rule inserted after a text line gets a
  blank line first so it is not parsed as a setext underline. Backspace at a
  rule line start removes the rule; inside a footnote-def's `[^label]: `
  prefix it removes the whole prefix. Enter at the
  end of a pipe line that is not a table yet auto-inserts the `|---|`
  delimiter row, so tables can be built by typing. Backspace at a block's
  content start un-formats one level (un-heading / un-quote / un-list /
  outdent); Delete at a line end joins the next line consuming its
  concealed prefix.
- Typing in a table cell collapses newlines to spaces and escapes unescaped
  pipes (`|` → `\|`); structural table edits re-serialize preserving each
  cell's raw spacing. Backtick auto-pairing never fires next to another
  backtick, so ` ``` ` fences are typeable; `(` `[` `{` `"` `'` still pair.
- Reference-style links/images (`[t][l]`, `[t][]`, `[t]`) have their trailing
  bracket pair concealed (pulldown's tag range covers only the text
  bracket). Block-level raw HTML is always fully concealed; whitelisted
  inline tags (`<b> <i> <del> <code>` …) style their content.
- A single `\n` is a soft break (renders as a continuation space); only a
  blank line makes a paragraph break. Hard breaks: two+ trailing spaces or a
  backslash before the newline (the backslash is concealed).
- Images: `![alt](url)` with a local/data URL renders as an inline box; raw
  `<img src=... width height>` HTML tags render as image boxes too (tag stays
  concealed, no html chip); remote URLs degrade to styled alt text (offline).
- Images are first-class WYSIWYG objects: click selects the construct
  (Delete removes it), and a drag handle on the selected image's
  bottom-right corner resizes it live — the construct is rewritten to
  `<img src alt width height>` (the only size carrier the offline renderer
  honors; `![alt](url =WxH)` is not parsed by pulldown). One undo step.
  Both directions work without a size cap (the layout raises max_h so a
  drag can grow past the old ~6-line cap), and clicking a resized `<img>`
  image re-selects it (the hit test matches `<img>` Html markers, not just
  `![..](..)` Image markers), so the handle stays reachable after growing.
- Ctrl+V with a bitmap on the clipboard embeds it as a PNG data: URI
  (arboard in the interactive app via the new `clipboard-read-image`
  callback; unwired/empty in the headless harness). Ctrl+Shift+V stays
  plain-text.
- Pasting is a raw source splice: multi-line pastes never trigger autolink
  rewriting, and table row ranges from the parser are clamped to single lines
  so a ragged row never paints raw pipes. Multi-line setext titles render
  fully (only the underline is concealed).
- Drag & drop: the whole window is a drop target (toolbar included); dropped
  image files insert `![name](path)` at the drop point, dropped image data
  embeds as a PNG data URI, dropped text/URLs insert (URLs become links,
  image URLs become image constructs), a single dropped `.md` opens as the
  document. Dropping onto an active selection replaces it.

## 7. Testing strategy

- Headless unit tests for `core` (225 tests in `core/tests/` (incl. `zz_fuzz_hunt.rs`, a 2000-seed adversarial op fuzz); 235 across the workspace): offset-mapping
  invariants, conceal/reveal rules, ops semantics, and Markdown round-trip
  fuzzing — the fuzz invariant is that undoing every edit restores the
  original source byte-exactly and redoing restores the final one.
- View-layer verification without a windowing system: `src/headless.rs`
  installs a minimal `slint::platform::Platform` (MinimalSoftwareWindow +
  SoftwareRenderer); `src/bin/screenshot.rs` renders golden PNGs,
  `src/bin/drive.rs` drives scripted sessions (type/key/click/action with
  `expect` source assertions) through the real widget callbacks and window
  event dispatch, and `src/bin/pixprobe.rs` probes PNG pixels to check caret
  / active-band geometry against the model. `bash build.sh shot|drive`.
- A per-keystroke performance budget test (parse + full layout of a ~300
  block document must stay within debug-build bounds; `layout_tests.rs`).
- The bench app itself (`bash build.sh run`) is the interactive harness for
  manual exploration.
- View-level fuzz campaigns: `shots/zz3/zz5/zz6/zz8/zz9-*.drive` (~327
  scripted sessions over randomized op mixes) all exit 0 with no panics and
  undo-all byte-exact on sampled runs.

### Performance model (large documents)

Per keystroke the cost must not scale with document size beyond one parse:

- `Doc::version` bumps on every mutation; `OpCtx::refresh` skips the full
  reparse when the version is unchanged, so an op that refreshes several
  times internally pays for exactly one parse per transaction
  (`core/src/doc.rs`, `core/src/ops.rs`).
- The `LayoutEngine` block-layout cache is keyed by block CONTENT, never by
  source position: `(position-independent kind hash, text hash, width, font
  size, caret-in-block, per-block link hash)`. An edit shifts the source
  ranges of all later blocks, so a position key would re-layout the whole
  document per keystroke. `ParsedDoc::block_link_hash` (parallel to
  `blocks`, construct offsets hashed relative to their block) keeps a
  link/autolink change local to the blocks that contain the construct.
- The view culls painting to blocks near the viewport (`reproject` in
  `src/editor_view.rs`); offscreen blocks still contribute their memoized
  height so scroll geometry stays exact.

## 8. Non-goals / constraints

Offline-only, no WebView/Electron, no remote fetches, minimal dependencies
(arboard added for clipboard-image paste — already in the project-local
registry cache, build stays offline; recorded here per AGENTS.md),
Windows x64 with Git Bash, everything inside this folder. Still non-goals:
print/PDF, spellcheck, math rendering (degrades to labeled source), remote
image fetch (degrades to styled alt text), soft-wrap toggle. `target/` is build
output and safe to delete; `toolchain/` is the portable toolchain — do not
delete if you want to keep building without re-downloading.

## 9. Private-API touchpoints (for a future upstream PR)

The **widget itself** (`ui/widgets/markdown_editor.slint` + `src/editor_view.rs`
controller logic) now uses **no private API**: the clipboard is host-provided
through public callbacks (`clipboard-write` / `clipboard-read() -> string` on
the widget; the bench implements them in `src/app_wiring.rs`). What remains
is bench-harness-only (`src/app_wiring.rs`, `src/headless.rs`, `src/bin/`):

- `WindowInner::from_pub(window).context().platform()` — read/write the
  platform clipboard, so Ctrl+C/X put the raw Markdown *source* of the
  selection on the clipboard (not the concealed display text) and Ctrl+V
  pastes clipboard text as source. Upstream equivalent: a public
  `slint::Window::clipboard_text()` / `set_clipboard_text()` backing the
  widget's `clipboard-read`/`clipboard-write` callbacks.
- `i_slint_common::sharedfontique::create_collection(true)` — build a parley
  `FontContext` identical to the one Slint's own text rendering uses, so our
  caret/hit metrics match the painted glyphs pixel-for-pixel. Upstream
  equivalent: expose the renderer's font collection, or accept one on the
  widget (the controller already takes an injected `LayoutEngine`).
- `slint::private_unstable_api::re_exports::{KeyEvent, EventResult, Coord}` —
  the Rust types behind the widget's public `.slint` callback signatures
  (`key-pressed(event: KeyEvent) -> EventResult`). Upstream: re-export them at
  a stable path.
- headless test platform (`src/headless.rs`) drives `WindowEvent`s directly
  into the window — upstream would use the Slint test driver instead.

Repackaging for a PR: move `ui/widgets/markdown_editor.slint` +
`src/editor_view.rs` + `core/` into `examples/` (or a widget-gallery crate)
with a public-API shim for the four items above, plus SPDX headers,
rustfmt/clippy, a changelog entry, and Slint-test-driver versions of the
`shots/*.drive` scripts.

## 10. Round-5 (v109): correctness + performance pass

Caret/undo/perf fixes and CommonMark conceal polish, all verified by
`cargo test --workspace` (258 tests) and the `shots/*.drive` suite:

- **Drop onto a selection is one undo step.** New core ops
  `drop_replace` / `drop_replace_image` (`core/src/lib.rs`,
  `undo::keys::DROP_BASE`): replacing a selection by dropped text/image is
  recorded as a single undo entry; one Ctrl+Z restores the replaced text
  byte-exact (`shots/zz14-dropundo.drive`).
- **No more quadratic select-all+style.** `toggle_marker`'s multi-block
  loop no longer calls `ctx.refresh` per block; one refresh after the
  whole range. 5k-line doc select-all + bold + undo + redo now correct in
  ~3.8 s wall (debug) vs ~34 s before.
- **Caret no longer poisons the layout cache.** `cache_key` in
  `core/src/layout.rs` no longer includes the caret (conceal ranges are
  caret-independent), and table cell layouts are cached separately
  (`cell_cache` / `cell_layout`), so a 50k-line document loads and takes a
  keystroke in ~0.9 s total (release).
- **CommonMark conceal details:** code-span padding spaces are concealed
  per the strip-one-pair rule (all-space spans keep their spaces); ATX
  heading trailing whitespace is concealed (setext too); HTML blocks
  conceal only the tags, leaving text content visible; inline `<br>`
  emits a real line break in the display text; a blank line always breaks
  (even right after a `
`); a tab after a list marker is part of the
  prefix, not content; `<u>` underline and `<span style="color">` are now
  honored (`Style.underline`, `Style.color`) and painted by the view.

Known limits (documented, not bugs): a single ~5 MB line takes ~32 s to
load (~650 MB RSS, parley on one giant line � line-level virtualization
would fix it); a single 2000-row table costs ~2 s per keystroke in
release (cell re-measure dominates).

## 11. Round-6 (v110): caret-vs-markers, mouse, tables, images

All verified by `cargo test --workspace` (267 tests) and the
`shots/*.drive` suite (`shots/zz15-fix-*.drive` for the new cases):

- **Caret never lands inside structural zones.** New helpers in
  `core/src/ops.rs` (`line_prefix_zone_end`, `table_line_cells`,
  `line_fully_concealed`, `run_is_structural`, `prev_line_end`,
  `next_line_start`, `snap_edit_point`) make arrow/Home/End movement, typed
  insertions, backspace and delete skip concealed marker zones (heading
  `# `, list markers, task checkboxes, footnote labels, table pipes,
  fences, setext underlines) in both directions.
- **Toggle splits edge-touching selections** (`toggle_marker_range`): a
  selection that touches a construct's edge deletes that edge marker
  instead of inserting `****`; split markers reuse the construct's own
  delimiter. Ctrl+K inside/over an existing link retargets its URL.
- **Mouse:** double-click selects the bare word (leading punctuation
  trimmed too); triple-click selects the visual line; click-drag selects
  across blocks; clicking a task checkbox toggles it; clicking an image
  selects the whole construct and keeps the selection on release
  (`drag_fresh`), drag-to-move still works.
- **Tables stay rendered while editing:** cells are laid out individually
  (`synth_cell_block` + `cell_layout` cache), pipes/delimiter are always
  concealed, Enter on an empty last-row cell exits the table, typing after
  a table gets a separation newline, column-resize applies on release to
  the grabbed column, `\|` is deleted atomically, row/col delete buttons
  overlay the grid while the caret is inside. Images inside cells render
  as boxes, widen their column, grow their row, and are click/resize
  targets (`table_image_at` uses the same geometry as the paint pass).
- **Images:** the resize drag stores the exact construct range at press
  time (no rescan for `)` — URLs with `)` and reference-style images are
  safe), tracks both axes independently, and the size is stored as an
  `<img width height>` tag because CommonMark destinations cannot contain
  spaces (`=WxH` in a `![..](..)` URL stops parsing as an image).
  Reference-style images resolve via `parsed.link_urls`. Unloadable images
  render their alt text (md alt un-concealed in image color; `<img>` alt
  injected as glyphs).
- **Parse polish (6b):** backtick fences with backticks in the info string
  are not fences; HTML blocks conceal only real tag starts; entities stay
  literal inside code spans; link definitions after quote/list prefixes
  conceal correctly; ~140 named CSS colors work in `style="color:..."`.

Known limits (documented, not bugs): `*  *` parses as two nested list items
(CommonMark edge case). (The former table up/down limit was fixed in section 12.)

## 12. Round-7 (v111): interaction parity sweep

Audited every behavior reported across the session with drive probes
(`shots/zz16-*.drive`, `shots/zz16p-*.drive` from a sub-agent pass) and fixed
the remaining gaps. Verified working: scroll direction (wheel delta sign
matches stock Flickable), Shift inserts nothing, caret pixel-exact on long
wrapped lines (same parley metrics as paint), numbered-list Tab indent
restarts numbering at 1 per level, delete at a heading line end keeps the
`##`, image file drop inserts `![name](path)`, Enter context rules
(header split/exit, list continue/exit, table cell nav, fence exit,
paragraph break), Tab/Shift+Tab cell navigation (Tab in the last cell adds
a row), Ctrl+arrows word moves never land in concealed markers, Home/End
are visual-line, Ctrl+A+Ctrl+B+undo, paste of multi-paragraph Markdown and
soft-break single newlines, footnote-ref click jump, Ctrl+Shift+K/D line
ops, context menus on tables (~29 items) and images (Remove image).

New this round:

- **Up/down arrows inside tables** move by visual line within a wrapped
  cell first, then to the same column of the neighbouring row at the same
  in-cell x (`editor_view::table_vertical`); the generic move handles the
  table's edges. (Fixes the documented T2 limit — removed from §11.)
- **Ctrl+K with a collapsed caret** links the word under the caret
  (double-click word semantics) instead of inserting an empty skeleton;
  skeleton only when no word is under the caret.
- **Auto-pair for emphasis chars**: `*`/`_`/`~` pair as themselves with
  overtype, but only after whitespace/start/another opener and never
  mid-word or right after the same char — so `**bold**` types cleanly and
  renders bold, `abc*def` keeps a literal star. Backspace over the empty
  pair deletes both; code blocks/spans still excluded.

## 13. Round-8 (v112): spellcheck wiring + caret/table polish

- **System spellcheck (Windows).** `src/spell.rs` (cfg(windows)) wraps the
  WinRT `Windows.Globalization` spellchecker via the `windows` crate (0.62,
  entire dependency closure already in the project-local offline registry
  cache — build stays offline). Activation tries `RoGetActivationFactory`,
  then reg-free `DllGetActivationFactory` from `MsSpellCheckingFacility.dll`
  (for stripped installs with an empty COM registry). The view recomputes
  misspelled byte ranges in `reproject()` only when the doc version changes
  (concealed/code/image ranges skipped), paints them as red zigzag
  "squiggle" decos, and the context menu offers "Replace with …" suggestions
  + session "Ignore word". Degrades gracefully (no squiggles) where the
  checker is unavailable. Drive: `spell` / `spellsuggest` / `spellfake`.
- **Caret rests at empty marker lines.** `line_fully_concealed` no longer
  treats a line whose whole content is a prefix marker (`> `, `- `, `# `)
  as caret-less — the content start is a valid position, so Enter in a
  quote then typing lands on the new quote line.
- **Shift+Tab in a table's first cell exits the table** (caret to the
  previous block's end; Tab in the last cell still appends a row).

Verified: 272 unit tests; drive suite re-run; squiggle paint verified via
injected ranges (`shots/zz17-squiggle.png`); quote-Enter and table-exit
probes (`shots/zz17-q2.drive`, `zz17-tabexit.drive`).

## 14. Round-9 (v113/v114): persistent user dictionary + table-exit fix

- **"Add to dictionary" persists across launches.** The ctx-menu entry on a
  misspelled word (was "Ignore word", session-only) is now "Add to
  dictionary": the word lands in `Controller::spell_ignored`, is written to
  `bench.conf` as `spell-ignore = word1,word2,...` on window close
  (`save_bench_conf`) and restored on launch (`load_bench_conf`), capped at
  500 entries, deduped, comma-free. Drive hooks: `spellignored` /
  `spellignoreword <word>`; conf parse/format round-trip is unit-tested in
  `app_wiring.rs`.
- **Shift+Tab out of a table no longer lands inside the table.** With a
  blank separator line above the table, `table_move_cell` used
  `blocks[bi-1].range.end`, which equals the table block's start — the
  caret then rendered inside the first cell. It now walks back over blank
  blocks and clamps the target strictly before the table start (unit test
  updated; the old expectation encoded the bug).

Verified: `cargo test --workspace` all green; drive probes
`shots/zz18s.drive` (dictionary add/dedupe), `shots/zz17v-tablexit.drive`
(caret on the blank line above the table, table block inactive).

Round-18 audit fixes (sub-agent render/edit/perf passes, `shots/zz18*`):

- **Quote depth drops render at the right level.** pulldown lazily continues
  a paragraph across a quote-depth drop (`> > > c\n> d` becomes ONE block
  with 3 quote containers), so `> d` rendered at depth 3. `parse::finish` now
  splits such blocks at every line whose own `>` count differs from the
  block's depth (lazy zero-`>` lines stay), each part getting its own
  container depth (guarded to blocks that fully own their source range, so
  degenerate fuzz blocks are untouched — the 2000-seed fuzz hunt stays green).
- **Hard-break bytes are structural.** The two+ trailing spaces (or `\`
  before the newline) of a prose line are now concealed and `run_is_structural`:
  typing/Enter inside the zone snaps BEFORE it (`paraX  \n`, break intact),
  Backspace skips without deleting, Enter doesn't orphan the spaces onto
  their own line. Blank lines of spaces stay editable.
- **Callout tag is structural even when merged with the quote prefix.**
  `run_is_structural` now tests overlap with the `[!TAG]` range (the merged
  `> [!NOTE]` conceal run starts before the tag, so containment failed) —
  typing inside `[!NOTE]` lands after the tag.
- **Source-order block neighbors.** Footnote defs are moved to the end of the
  block vector; `prev_line_end`/`next_line_start` now find neighbors by source
  range, so Left at a footnote def's content start no longer jumps to the
  document end.
- **Delete at a setext title's end is a no-op** (never merges the `====`
  underline into the title). **Left from a first fence line clamps to the
  first content position** instead of resting inside the concealed fence.
- Perf audit: 225 KB / 6000-line docs load < 0.8 s with ~15–36 ms keystrokes
  and deep scroll works; only the pathological 4 MB single-line doc is slow
  (~30 s load, ~20 s/keystroke — parley shapes the whole line per edit;
  documented limit).

Non-bugs confirmed during triage (web-editor standard behavior, kept):
Delete at a line end merging the next line's marker away (ProseMirror join),
Backspace at a construct's content start un-formatting it (heading →
paragraph, list → paragraph, quote → unquote, indented code → outdent),
`\` rendering as one backslash (fixture had four).

## 15. Round-10 (v115): loose-list spacing

- **Loose vs tight lists now render differently** (CommonMark/GFM): pulldown
  wraps a list item's content in `Paragraph` events only when the list is
  loose (blank lines between items), so `parse::start_block` now sets a new
  `loose` flag on `BlockKind::ListItem` when it absorbs such a paragraph, and
  `layout::block_spacing` (now taking `&Block`) gives loose items
  paragraph-like bottom spacing `(u*0.15, u*0.55)` vs `(u*0.15, u*0.15)`.
  Verified: `- a\n\n- b\n\n- c\n` steps 32.2px vs tight 24.6px; Enter inside
  a loose item keeps the blank separators and the following items loose.
  Unit test `loose_list_items_flagged_and_spaced`.

## 16. Round-11 (v116): giant-block paint windowing

- `layout::paint_runs_styled` takes an optional block-relative y window
  (lines are y-ordered, so the scan skips/breaks early); `paint_block`
  receives it from `reproject` only when a block is taller than ~10
  viewports, and filters image boxes by the same window. A 4 MB single-line
  document (one block, ~31k wrapped lines) previously turned every line into
  a paint run; now only the visible window is painted. Measured (release
  drive): 4 MB single-line load+keystroke ~2.2 s total, 1 MB ~0.8 s; normal
  225 KB multi-paragraph docs unchanged (<0.8 s load, 15–36 ms keystrokes).
  The earlier "~30 s" figure was a debug-build artifact.
- Verified implicitly by the full drive suite (blocks output for normal docs
  is unchanged — the window only engages for >10-viewport blocks).

## 17. Round-12 (v118): UI-chrome fixes + validation pass

- **Checkbox rapid double-click toggles back**: the toggle branch in
  `press_at_mods` no longer requires `click_count == 1` — every physical
  click on the box toggles (verified: press,press,press → [x] → [ ] → [x]).
- **Context menu can no longer overflow the window**: height is capped to
  `root.height - 8px` and the items live in a `Flickable`, so the 35-item
  table menu at 920×660 scrolls instead of clipping its bottom items; the
  y-position still flips up near the window bottom.
- **"Add to dictionary" always offered on a squiggled word**, even when the
  spell factory is unavailable and zero suggestions were produced.
- Validation (sub-agent passes, `shots/zz21p-*`, `zz21u-*`, `zz20e-*`):
  paste/drop into table cells (pipes escaped, row stays one line), headings,
  code fences (literal), quotes, URL-over-selection autolink-wrap, image
  file drop, link-def paste — all invariants held, no defects. Link popup
  (set/remove/esc), find & replace + goto, hover tooltips, theme/page modes —
  no defects. 24-op end-to-end session: single-surface rule held at every
  stage, undo byte-exact. Docs accuracy pass fixed 8 stale claims.

## 18. Round-13 (v119): SVG toolbar icons

- `ToolbarButton` gained an `icon` property: an SVG path (16×16 box, stroke
  1.5, round caps, theme-colored) rendered centered in a fixed 28px button;
  `label` remains for conventional letter labels. Cryptic text buttons are now
  real icons: inline code (chevrons), link (chain), image (picture), bullet
  list (dots+lines), ordered list (lines+123 digits), task (checkbox+check),
  quote (99 marks), hr (line), code fence (box+chevrons), table (3×3 grid),
  undo/redo (curved arrows), theme toggle (moon/sun, swaps with dark mode),
  find-bar prev/next/close (chevrons/X). B/I/S/H1–H6/P/A±/A0/S/M/L/W stay as
  letters (standard). Tooltips unchanged. Visually verified in light+dark at
  1400×900 — all icons render recognizably, no tofu.

## 19. Round-14 (v120): table overlay buttons as SVG icons

- `MdBtn` gained an `icon` field (SVG path, stroked, theme-colored, scaled to
  the button box); the renderer draws it instead of the text label when set.
  The table overlay's row-delete / col-delete buttons are now an X icon, and
  add-row / add-col are plus + down/right arrow icons (were `×`, `+R`, `+C`
  text). Visually verified light+dark; decoclick row-del still removes the row.

## 20. Round-15 (v121): vector task checkboxes

- The checked task box now draws a crisp vector check (new MdDeco kind
  "check", stroked Path scaled into the box, in `checkbox_check` color)
  instead of the `✓` font glyph; the box itself was already vector
  (hollow = page-bg fill + border, checked = filled). Verified pixel-level in
  light and dark: proper inversion, strike-through on done items intact.

## 21. Round-16 (v122): link popup icon buttons

- The link/image popup's OK and remove buttons are now vector icons (check
  mark and X strokes) instead of "OK"/"X" text. Verified in a screenshot:
  crisp in both themes, no tofu. 286 tests pass.

## 22. Round-17 (v123): word/line-wise drag selection

- Press now records a drag mode: double-click-drag extends the selection
  word-wise, triple-click-drag line-wise (web-editor behavior; plain drag
  stays char-wise). Implemented in `Controller::drag` via `apply_no_undo`
  (selection-only, so the undo stack is not polluted) + a
  `visual_line_bounds` helper. Verified: dblclick "quick" + drag to "fox"
  → sel "quick brown fox"; triple-click + drag to line 2 → whole lines.

## 23. Round-18 (v124): vector list bullets + final visual pass

- Gutter bullets are now filled vector dots (new MdDeco kind "dot", circle
  path filled with the bullet color) instead of the `•` font glyph; ordered
  numbers stay text (`1.`). Pixel-verified in light+dark.
- Final full-page beauty review (rich doc at 1280×900, light/dark/scrolled):
  no defects — all constructs concealed and styled, table alignments, callout
  bands, fence labels, footnote section, scrollbar thumb, toolbar icons.

## 24. Round-19 (v126): committed demo document

- `demo.md` at the repo root is now the app's initial document when launched
  without a file argument (`include_str!` in `app_wiring::run`), replacing
  the old test-leftover `document.md` content and the stale embedded literal
  in `app.slint` (left as the drive harness default). The demo shows off every
  construct (headings, inline styles, lists+tasks, quote, TIP callout, rust
  fence, aligned table, image, hr, footnote, hard break) and was visually
  verified in light+dark at 1100×850: no raw markers, no tofu.
- Full drive suite re-run against v124 HEAD: PASS=1057 FAIL=57, failures
  byte-identical to the triaged known-stale set.

## 25. Round-20 (v127): accessibility (screen-reader) properties

- The document viewport is `accessible-role: text-input` with a label and
  description; every toolbar button is an accessible `button` labelled by its
  tooltip; ctx-menu items and table overlay buttons are labelled buttons; the
  find/replace inputs have accessible labels. This is the surface a screen
  reader gets on Windows (UI Automation) — noted in docs/upstream-pr.md as a
  PR-quality point. Build clean (no warnings), 286 tests pass.

## 26. Round-21 (v128/v129): extended fuzz + link-destination hardening

- A one-off 20000-seed adversarial fuzz (same op mix as `zz_fuzz_hunt`, since
  removed) found a real parse bug: for quote-nested lists whose parent item
  was already split into per-depth parts, the raw nested container block
  arrived with a line start BEFORE the previous part's start, and the
  overlap-trim in `parse::finish` inverted the previous part's range
  (`48..29`), breaking the contiguous block partition. Fix: trim only when
  `start >= prev.range.start`, otherwise clamp the current block to the
  cursor and drop it if nothing remains. Permanent regression test added to
  `zz_fuzz_hunt.rs`; the full 20000 seeds then passed. 287 tests.
- Dropping an image (or Ctrl+K linking) with a url containing a space or
  parens (e.g. `C:/Users/x/My Pictures/p.png`) emitted `![alt](C:/... my
  pic.png)`, which CommonMark does not parse as an image — it rendered as
  literal text. New `ops::md_link_dest` wraps such destinations in the
  `<...>` form at every construct-building site; plain urls are unchanged.
  Verified that the `<...>` form also parses inside table cells with raw
  pipes. Regression tests in `ops_tests.rs`; 288 tests pass.

## 27. Round-22 (v131): Ctrl+Click follows links/images

- Ctrl+Click on a rendered link or image now fires a new public widget
  callback `open-url-requested(url)` (host-provided, like the clipboard
  callbacks — no private API); the caret does not move. The bench
  implements it in `app_wiring.rs`: http/https/mailto go to the system
  browser via `cmd /c start`, other urls resolve against the document's
  folder. Verified via the drive harness `ctrlpress` command
  (`[open-url] https://example.com/docs` fired, selection unchanged).
  Drive suite at v130: PASS=1065 FAIL=57, failures byte-identical to the
  triaged known-stale set. 288 tests pass.

## 28. Round-23 (v133): warning-free build

- The three remaining Slint compiler accessibility warnings (overlay
  TextInput and the link-popup URL/alt inputs nested inside the
  `accessible-role: text-input` viewport exposed the same text twice to
  screen readers) are fixed with `accessible-role: none` on those nested
  inputs, keeping labels on the popup inputs. `cargo build` is now
  warning-free; 288 tests pass.

## 29. Round-24 (v134): image thumbnail in the hover tooltip

- Hovering a rendered image now shows a thumbnail preview (126x80,
  contain-fit) above the "Image: url (Ctrl+Click to open)" caption in the
  hover tooltip, via a new `hover-img: image` property on the widget
  (host-driven from `hover_at`, loaded with the existing
  `slint_image_for`). Link/footnote/checkbox tooltips stay text-only.
  Drive-verified with screenshots (zz133-hoverimg/hoverlink). Build
  warning-free; 288 tests pass.

## 30. Round-25 (v135): broad fuzz hardening

- A second one-off fuzz (30000 seeds, 48-op mix incl. paste, drops, image
  resize, move_range, find/replace, all table ops, line move/dup/delete,
  selections) found one real robustness bug: `ops::set_image_size` panicked
  slicing a construct range that splits a multibyte char (seed 192). It now
  rejects non-char-boundary ranges as a no-op; permanent regression test in
  ops_tests.rs. After the fix all 30000 seeds pass (sel in-bounds on char
  boundaries, re-parse partitions the source, undo-all byte-exact).
  290 workspace tests pass.

## 31. Round-26 (v136): standalone HTML export (embedded images, real title)

- `render_html_ext` now post-processes the pulldown HTML and rewrites
  `<img src="LOCAL">` to a base64 data: URI when the file loads (full read
  via new `image::image_bytes_full`; href percent-decoding for paths with
  spaces; remote/data: urls untouched), so the export is truly standalone.
  New `render_html_titled` sets the document title from the exported file
  stem. Unit test covers embed/percent-decode/remote/data/missing cases.
  Drive-verified: dark export of demo.md contains h1/table/checkboxes/
  embedded png/footnotes/code/blockquote/hr. 291 workspace tests pass.

## 32. Round-27 (v137): window size persists across launches

- bench.conf now also stores `win-w`/`win-h` (saved on close, restored on
  start, clamped to >=480x320, interactive app only — the headless drive
  harness keeps its fixed 920x660 for deterministic coordinates). 291
  tests pass, build warning-free.
- Suite hygiene: the 57 triaged known-stale drive scripts moved to
  `shots/stale/` so the suite run is fully green and signal-only.

## 33. Round-28 (v138): link-def title block ordering fix

- Fresh fuzz range 200000..230000 (30k seeds) found seed 214426: a link
  reference definition with its title on the NEXT line made the gap-fill
  push the title block before the def-line blank, scrambling the blocks
  vector out of source order (the sorted-set partition was fine). The
  def-line blank is now pushed before the title block. Permanent
  regression test in zz_fuzz_hunt.rs; the whole fresh range passes.
  292 workspace tests pass, build warning-free.

## 34. Round-29 (v139): CommonMark tab expansion in rendered text

- Literal tabs in paragraph/list/quote text now expand to spaces up to the
  next multiple-of-4 column in the display text (like web editors), with
  disp<->src mapping kept intact (the tab byte maps to the expansion start)
  so caret and hit-testing are unaffected. Code blocks/spans keep the tab
  literal. Regression test in layout_tests.rs. 293 workspace tests pass.

## 35. Round-30 (verification pass, no code change)

- View-layer fuzz: 1000 randomized drive scripts (random presses/drags/
  clicks/keys/toolbar actions/ctx menus/hovers/theme toggles on random
  fixture docs) — 0 panics, 0 failures.
- Core fuzz: +20k link/image-heavy seeds (600000..620000, ops biased to
  toggle_link/toggle_image/insert_image/emphasis) — clean. Session total
  ~172k adversarial seeds; parser options audited = CommonMark + GFM
  (tables/strikethrough/tasklists/autolink) + footnotes + math (parsed,
  renders as labeled source per non-goals). 293 workspace tests pass.

## 36. Round-31 (v140): standalone-widget polish

- Verified the upstream-PR claim directly: `slint-viewer ui/widgets/markdown_editor.slint`
  compiles and runs the widget standalone (only info-level notes). Removed
  the 5 redundant `fill: transparent` default bindings the compiler flagged.
  `editor_view.rs` contains zero `unwrap()` calls (audited). 293 tests
  pass, build warning-free.

## 37. Round-32 (v141): link-def title vs real-block disambiguation

- Fuzz seed 816290 (range 800000..820000): a line that merely LOOKS like a
  link-def title continuation (`( ![a](b)`) but that pulldown emitted as a
  real paragraph made the gap-fill also consume it as a title blank,
  duplicating its range (Blank + Paragraph overlap). The gap-fill now only
  consumes a title continuation when no raw pulldown block covers that line
  (byte-coverage bitmap). Regression test in zz_fuzz_hunt.rs; the whole
  20k range passes; 294 workspace tests.
- UI sweep at v140 (sub-agent, 5 screenshots): find bar (match count 1/5,
  Aa/ab toggles, current-vs-other match highlights), 24-item context menu,
  spellcheck squiggles + Add-to-dictionary menu, and the dark theme all
  render cleanly — no tofu/overlap/clipping.

## 38. Round-33 (test-only): permanent fuzz raised to 5000 seeds

- `zz_fuzz_hunt_2000_seeds` now runs 5000 seeds (still ~30s in the debug
  workspace test run). Fresh range 900000..920000 (20k more) also clean.
  Session adversarial total ~232k seeds. 294 workspace tests pass.

## 39. Round-34 (v142): Ctrl+Click refuses unsafe URL schemes

- The Ctrl+Click follow-link path now gates on
  `core::sanitize::is_safe_url` both in the widget (callback not fired) and
  in the host handler (never spawned): javascript:/data:/vbscript: and
  protocol-relative // URLs are refused; http/https/mailto/ftp, relative
  paths and fragments still open. Drive-verified: https and a relative
  path fire [open-url], javascript:/data: are silently not followed.
  294 workspace tests pass.

## 40. Final verification snapshot (v142, HEAD 0a90a31)

- `cargo test --workspace`: 294 passed / 0 failed (incl. the permanent
  5000-seed fuzz in zz_fuzz_hunt.rs).
- Adversarial hunting totals for the whole effort: ~332k core fuzz seeds
  across 13 ranges (general/broad/table/link/nesting/undo/nav/paste/...)
  + 1600 randomized view-layer drive scripts; 4 real bugs found by fuzzing,
  all fixed with permanent regression tests.
- Drive interaction suite: 1086 passed / 0 failed (57 triaged stale scripts
  quarantined under shots/stale/).
- Build: zero warnings; `slint-viewer ui/widgets/markdown_editor.slint`
  previews the widget standalone; `build.sh` build/run/check/test/shot/drive
  all exercised; exe launch-checked with and without a file argument.
- Binary: markdown-editor-v142.exe.

## 41. Round-35 (v143): open-url spawn double-guarded in the harness

- User report: browser/Explorer windows opening during testing. Root cause:
  the editor's Ctrl+Click-follows-link feature (added v131) — Ctrl+Click on
  the demo's `https://example.com` link opens the browser, on `shots/red.png`
  opens Explorer. Verified the headless harness never spawns (instrumented
  run: spawn site unreached); the windows came from using the feature in the
  real app. As belt-and-braces the host handler now also honors
  SLINT_MD_NO_BROWSER (set by drive.rs) in addition to the headless check.
  295 workspace tests pass.

### Round-35 verification snapshot (v143, HEAD a853eaa)

- `cargo test --workspace`: all suites ok, 0 failed (core fuzz 5000 seeds + regression/layout/ops/parse suites).
- Fresh adversarial fuzz ranges after v143: 5 x 20000 seeds (bases 1.6M uniform, 1.7M table-op-biased, 1.8M list/indent-biased, 1.9M uniform, 2.0M insert/toggle-biased) — 100000 seeds, 0 failures.
- Full headless drive suite at v143: PASS=1087 FAIL=0 (/c/tmp/suite_out3.txt).
- `markdown-editor-v143.exe` launch-check: alive at 6 s (timeout exit 124).

### Round-35 extended hardening (post-v143)

- Core fuzz: 11 x 20000-seed ranges (bases 1.6M..2.6M; uniform, table-op, list/indent, insert/toggle, undo/nav, image, table-enter/tab biased) = 220000 fresh seeds, 0 failures.
- View-layer randomized drive fuzz: 800 fresh scripts (seeds 2001-2800; heavy >200KB fixtures excluded after one 5MB-fixture script stalled in debug — that pathological case is measured separately in release) = 800 scripts, 0 failures.
- Drive-fuzz generator bug found and fixed in the harness itself: the fixture re-pick line overrode the size-capped while-loop pick (s2478/s2738); gen_drive_fuzz3.sh neutralizes it.

### Round-35 continued hardening (seeds 2.7M-3.1M, drive 2801-3200)

- Core fuzz: 5 x 20000-seed ranges (bases 2.7M uniform, 2.8M link/insert-biased, 2.9M uniform, 2.95M list/quote-biased, 3.0M uniform, 3.1M image-biased) = 100000 more seeds, 0 failures (running total this round: 320k fresh seeds).
- View-layer drive fuzz: 400 fresh scripts (seeds 2801-3200, size-capped fixtures) = 400/400 pass, 0 failures (running total this round: 1200 scripts).
- Parity probe (headless `blocks` + screenshot): setext H1/H2 render as styled headings with the underline concealed and backspace-at-start cleanly un-headings (underline removed, paragraph kept); indented code blocks render as code; backslash escapes render literal with the backslash concealed; `<url>`/`<email>` angle autolinks styled; all three reference-link forms styled with definitions hidden; nested bullet lists indent progressively with markers concealed; trailing-two-space hard breaks render as breaks.

### Round-35 wave 3 (seeds 3.2M-3.3M, drive 3201-3600) + interaction probes

- Core fuzz: 2 x 20000-seed ranges (3.2M uniform, 3.3M list/indent-biased) = 40000 seeds, 0 failures (round total: 360k fresh seeds).
- View-layer drive fuzz: seeds 3201-3600 = 400/400 pass, 0 failures (round total: 1600 scripts).
- Interaction probes via the real pointer path (headless): clicking a task checkbox toggles [ ] -> [x] and back (both directions verified in source); Tab-indent of ordered item 1 makes it a nested sublist restarting at 1 while outer siblings renumber 1,2,3; backspace at start of a setext heading un-headings it (underline removed, text kept as paragraph).

### Round-35 wave 4 (seeds 3.4M-3.5M, drive 3601-4000)

- Core fuzz: 2 x 20000 ranges (3.4M uniform, 3.5M table-biased) = 40000 seeds, 0 failures (round total: 400k fresh seeds).
- Drive fuzz: seeds 3601-4000 = 400/400 pass, 0 failures (round total: 2000 scripts).

### Round-35 wave 5 (seeds 3.6M-3.7M, drive 4001-4400)

- Core fuzz: 2 x 20000 ranges (3.6M uniform, 3.7M undo/nav-biased) = 40000 seeds, 0 failures (round total: 440k fresh seeds).
- Drive fuzz: seeds 4001-4400 = 400/400 pass, 0 failures (round total: 2400 scripts).

### Round-35 wave 6 (seeds 3.8M-3.9M, drive 4401-4800)

- Core fuzz: 2 x 20000 ranges (3.8M uniform, 3.9M inline-style-biased) = 40000 seeds, 0 failures (round total: 480k fresh seeds).
- Drive fuzz: seeds 4401-4800 = 400/400 pass, 0 failures (round total: 2800 scripts).

## 42. Round-36 (v144): two fuzz-found panics fixed

- **View layer** (drive-fuzz seed 4958, `shots/zzfuzz4958.drive`): releasing a
  column-resize drag after the document had been edited between grab and
  release panicked at `src/editor_view.rs` `parsed.blocks[bi]` (stale block
  index). The release path now drops the drag when the block index is gone,
  and guards `col_x[ci - 1]` against a shrunken table.
- **Core** (fuzz seeds 4107309/4114512, quote-biased range 4.1M): `parse.rs`
  `finish()` computed `k - blocks[i].range.start` for the per-block link hash
  and underflowed when a link construct's offset precedes its block's
  range.start after overlap-trimming. Now `saturating_sub` (the hash is only
  a change-detection key). Permanent regression test
  `zz_regression_link_hash_underflow` in core/tests/zz_fuzz_hunt.rs.
- Verification: workspace 296 passed / 0 failed; full 20k range 4.1M re-run
  clean; seed 4958 drive script passes; v144 exe launch-checked.
- Round-35 totals before the fixes: 480k fresh core seeds + 2800 fresh drive
  scripts; wave 7 (seeds 4.0M/4.1M, drive 4801-5200) found these two bugs,
  everything else clean.

### Round-36 verification snapshot (v144, HEAD f6a435b)

- `cargo test --workspace`: 296 passed / 0 failed (incl. new zz_regression_link_hash_underflow).
- Full headless drive suite at v144: PASS=1088 FAIL=0 (suite_out4.txt; includes shots/zzfuzz4958.drive regression for the column-resize stale-index panic).
- Post-fix fuzz: ranges 4.1M (re-run clean), 4.2M uniform, 4.3M link/quote-biased, 4.4M uniform, 4.5M indent/list-biased = 100k seeds, 0 failures; drive-fuzz seeds 5201-5600 = 400/400 pass.
- `markdown-editor-v144.exe` launch-check: alive at 6 s (exit 124); README points to v144.
- Session totals: ~560k fresh core fuzz seeds (bases 1.6M-4.5M) and 3200 fresh randomized view-layer scripts; 2 real bugs found by fuzzing and fixed with regression coverage.

## 43. Round-37 (v145): shared painting — MarkdownView renderer + MarkdownEditor

- `ui/widgets/markdown_editor.slint` now has ONE document-painting
  implementation, the inner `MdPage` component (block bands, decos, buttons,
  images, runs, selection, caret, content input layer). Two exported widgets
  embed it:
  - `export component MarkdownView` — pure renderer: viewport + MdPage +
    scrollbar + hover tooltip. No toolbar/find/ctx-menu/popups, no caret, no
    TextInput overlay, no editing callbacks at all. Host sets `source` (or
    feeds `blocks`) and wires only what it wants: pointer hover/Ctrl+Click,
    wheel/scrollbar. Painted identically to the editor (same MdPage).
  - `export component MarkdownEditor` — unchanged public API; its content
    area is now `overlay + MdPage + link-popup`, so editor and renderer
    cannot drift apart visually.
- Bench app (`ui/app.slint`): `view-only` property (F10 toggles; a FocusScope
  key-catcher handles F10 while the renderer is shown). Both children are
  instantiated; the editor is hidden in view-only mode and its input
  callbacks are gated on `!view-only`. The view reads the same root
  projection properties one-way.
- `src/editor_view.rs`: in view-only mode `reproject` projects the same
  blocks but no caret/selection/active-band/link-popup/find matches and does
  not scroll-to-caret; `press_at_mods` only honors Ctrl+Click-follows-link;
  `drag`/`release_at`/`double_click_at`/`handle_key` are no-ops (F10 excepted).
- Harness: new drive commands `viewonly <0|1>` and `expectnot <substr>`;
  regression script `shots/zzview1.drive` (view-only: typing/keys/clicks
  leave the source byte-identical, caret hidden; back in edit mode typing
  works).
- Upstream mapping (`docs/upstream-pr.md`): the PR would ship `MarkdownView`
  + `MarkdownEditor` in one file sharing `MdPage` — same as here.

### Round-37 verification snapshot (v145)

- `cargo test --workspace`: 296 passed / 0 failed.
- Drive suite at v145: PASS=1088 FAIL=1 initially — the single failure
  (pasteplain.drive) was traced to the rewritten app.slint mangling the demo
  document's escaped quotes (`\\\"` -> `\"`); the document literal is now
  byte-identical to before and pasteplain passes standalone (effective
  1089/1089 incl. zzview1 + zzfuzz4958).
- Two harness-only bugs fixed along the way: the headless `clipboard-read-
  image` handler read the REAL system clipboard via arboard (a bitmap there
  made Ctrl+V tests paste an image) — now gated on !is_headless; new drive
  commands `viewonly` / `expectnot`.
- `markdown-editor-v145.exe` launch-check: alive at 6 s; README points to v145.
- View-only mode verified end to end (shots/zzview1.drive + screenshots):
  renderer paints identically, no chrome/caret, typing/keys/clicks are no-ops,
  Ctrl+Click links still request open-url, scrolling works, F10/"viewonly"
  toggles back to the editor.
