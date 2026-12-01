//! slint-markdown-bench — minimal desktop test bench for native Slint
//! Markdown work. The UI lives in ui/app.slint; this entry point only
//! instantiates and runs it.

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;
    app.run()
}
