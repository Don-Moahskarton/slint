# Slint-markdown

A minimal, self-contained test bench for developing a **native Markdown
editor (WYSIWYG) in Rust + Slint** — no WebView, no browser engine, no
Electron. This folder is a standalone project: it shares nothing with any
other codebase and needs nothing installed system-wide.

## What it is right now

A tiny desktop app (`ui/app.slint`) with a split view: a multiline plain
text editor on the left holding the Markdown **source**, and a `StyledText`
preview on the right that markdown-parses and styles it at runtime (Slint
>= 1.19). It is the smallest useful harness for Markdown work: editing logic
goes into Rust against the source string, rendering logic into the styled
projection. The architectural plan is in [docs/plan.md](docs/plan.md).

## Layout

```
Slint-markdown/
├── README.md               this file
├── docs/plan.md            architectural decisions (self-contained)
├── Cargo.toml              the bench crate — its only dependency is `slint`
├── build.rs                compiles ui/app.slint at build time (slint-build)
├── src/main.rs             entry point: create AppWindow, run
├── ui/app.slint            the whole UI (source editor + styled preview)
├── rust-toolchain.toml     stable channel, resolved by the local rustup
├── build.sh                build / run / check / test via the local toolchain
├── toolchain/              PORTABLE toolchain, lives inside this folder
│   ├── rustup/             RUSTUP_HOME — rustup + the stable toolchain
│   └── cargo/              CARGO_HOME — cargo, proxies, slint-viewer, crate cache
└── target/                 build output (gitignored, safe to delete)
```

## Toolchain

- **Rust**: installed by `build.sh` into `toolchain/` via `rustup-init` with
  `RUSTUP_HOME`/`CARGO_HOME` pointed inside this folder. First run downloads
  it (needs network once); afterwards the folder is self-contained and the
  crate registry cache travels with it. Host target is
  `x86_64-pc-windows-msvc`; the linker comes from Visual Studio 2022 Build
  Tools (`link.exe`), which `cc` locates automatically — on a machine
  without MSVC, either install the C++ build tools or switch the host to
  `x86_64-pc-windows-gnu` and provide a mingw-w64 `gcc`.
- **Slint**: Slint has no separate binary toolchain — the `.slint` compiler
  is the `i-slint-compiler` crate, pulled in by the `slint`/`slint-build`
  crates and run at build time by `build.rs`. Additionally
  `slint-viewer` (the standalone `.slint` previewer) is installed into
  `toolchain/cargo/bin/slint-viewer.exe`, so you can preview any `.slint`
  file directly:
  `toolchain/cargo/bin/slint-viewer.exe ui/app.slint`

## Build / run

From Git Bash on Windows x64:

```bash
cd /c/LocalStorage/Slint-markdown
bash build.sh          # cargo build  (first run installs the toolchain)
bash build.sh run      # cargo run — opens the bench window
bash build.sh check    # cargo check
bash build.sh test     # cargo test
```

The bench resolves **Slint 1.19.1** (see `Cargo.lock`).
