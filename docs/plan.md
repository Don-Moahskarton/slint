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
- Dependencies are kept minimal on purpose: the bench's only runtime
  dependency is `slint`. Any future editor crates (parser, layout) are added
  one at a time, each justified in this document.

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
       - projects `core` output into Slint items: one item per Markdown block;
         inactive blocks render as StyledText, the active block is editable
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

## 6. Scope ladder (incremental milestones)

1. **Source/preview split** — done in this bench (`TextEdit` source +
   `StyledText` `@markdown` preview).
2. **Block-level WYSIWYG** — all blocks render styled; the block under the
   caret is the editable one; Enter/Backspace split/merge blocks; toolbar
   ops route through `core`. Primary milestone.
3. **Inline WYSIWYG inside the active block** — the overlay-input approach of
   §3, with per-run parley layout of §4.
4. **Full-document inline WYSIWYG** (Typora-grade) — only after 3 is solid;
   this is the large one and is deliberately last.

## 7. Testing strategy

- Headless unit tests for `core`: offset-mapping invariants, conceal/reveal
  rules, and Markdown round-trip fuzzing (`source -> project -> edit ->
  source` must be byte-stable where the edit is a no-op).
- Golden-render screenshots of `.slint` components (via `slint-viewer` /
  offscreen rendering) for the view layer.
- A per-keystroke performance budget test (parse + project must stay within
  a few ms for typical documents).
- The bench app itself is the interactive harness for manual exploration.

## 8. Non-goals / constraints

Offline-only, no WebView/Electron, no remote fetches, minimal dependencies,
Windows x64 with Git Bash, everything inside this folder. `target/` is build
output and safe to delete; `toolchain/` is the portable toolchain — do not
delete if you want to keep building without re-downloading.
