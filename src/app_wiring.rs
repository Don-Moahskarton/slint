//! Wiring between the AppWindow (Slint) and the Controller (core): the same
//! wiring is used by the interactive app and the headless harnesses.

use crate::editor_view::Controller;
use crate::AppWindow;
use slint::private_unstable_api::re_exports::EventResult;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

pub fn wire(
    app: &AppWindow,
    save_path: Rc<RefCell<Option<std::path::PathBuf>>>,
) -> Rc<RefCell<Controller>> {
    let app: AppWindow = app.clone_strong();
    let scale = app.window().scale_factor();
    let mut width = app.window().size().width as f32 / scale - 2.0;
    if width < 200.0 {
        // window not laid out yet (e.g. wired before show): the
        // content-width-changed callback corrects this on first layout
        width = 918.0;
    }
    // Lay out with the same font collection Slint itself renders with, so
    // parley metrics and painted glyphs agree (no caret drift on long lines).
    let collection = i_slint_common::sharedfontique::create_collection(true);
    let font_context = parley::FontContext {
        collection: collection.inner,
        source_cache: collection.source_cache,
    };
    let controller = Rc::new(RefCell::new(Controller::with_engine(
        &app.get_document().to_string(),
        width,
        slint_markdown_core::layout::LayoutEngine::with_font_context(font_context),
    )));

    controller.borrow_mut().reproject(&app);

    // ------------------------------------------------------------------
    // Host-provided clipboard for the widget (PR note: this is the bench's
    // ONLY use of the private platform API for clipboard; upstream Slint
    // would expose this publicly — see docs/plan.md §9). The headless
    // platform implements the same Platform methods in-memory.
    // ------------------------------------------------------------------
    {
        let app2 = app.clone_strong();
        app.on_editor_clipboard_write(move |text| {
            use slint::private_unstable_api::re_exports::WindowInner;
            WindowInner::from_pub(app2.window())
                .context()
                .platform()
                .set_clipboard_text(&text.to_string(), slint::platform::Clipboard::DefaultClipboard);
        });
    }
    {
        let app2 = app.clone_strong();
        app.on_editor_clipboard_read(move || -> slint::SharedString {
            use slint::private_unstable_api::re_exports::WindowInner;
            let t = WindowInner::from_pub(app2.window())
                .context()
                .platform()
                .clipboard_text(slint::platform::Clipboard::DefaultClipboard);
            slint::SharedString::from(t.unwrap_or_default().as_str())
        });
    }

    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_content_pressed(move |x, y, ctrl, shift| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.press_at_mods(x as f32, y as f32, ctrl, shift, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_content_dragged(move |x, y| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.drag(-1, x as f32, y as f32, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_content_context(move |x, y| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.ctx_open_at(x as f32, y as f32, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_ctx_action(move |name| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.ctx_action(&name.to_string(), &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_ctx_dismissed(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.ctx_dismiss(&app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_content_released(move |x, y| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.release_at(x as f32, y as f32, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_content_hover(move |x, y| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.hover_at(x as f32, y as f32, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_content_dropped(move |x, y, data| {
            let mut open = None;
            if let Ok(mut c) = c.try_borrow_mut() {
                c.drop_at(x as f32, y as f32, &data, &app2);
                open = c.take_open_requested();
            }
            if let Some(p) = open {
                // invoke AFTER the borrow is dropped (the handler sets the
                // document, which re-enters the controller via document-synced)
                app2.invoke_editor_open_requested(slint::SharedString::from(p.to_string_lossy().as_ref()));
            }
            slint::private_unstable_api::re_exports::DragAction::Copy
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_content_double_clicked(move |x, y| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.double_click_at(x as f32, y as f32, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_deco_clicked(move |index, payload| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.deco_click(index, &payload.to_string(), &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_overlay_edited(move |text| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.handle_edited(&text.to_string(), &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_overlay_key_pressed(move |ev| {
            let (mut save, mut open_dlg, mut save_as) = (false, false, false);
            let r = match c.try_borrow_mut() {
                Ok(mut c) => {
                    let r = c.handle_key(&ev, &app2);
                    save = c.take_save_requested();
                    open_dlg = c.take_open_dialog_requested();
                    save_as = c.take_save_as_requested();
                    r
                }
                Err(_) => EventResult::Reject,
            };
            if save {
                // invoke AFTER the borrow is dropped: the save handler borrows
                // the controller to read the source
                app2.invoke_editor_save_requested();
            }
            if open_dlg {
                app2.invoke_editor_open_dialog_requested();
            }
            if save_as {
                app2.invoke_editor_save_as_requested();
            }
            r
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_link_popup_applied(move |url| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.link_popup_applied(&url.to_string(), &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_link_popup_alt_applied(move |alt| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.link_popup_alt_applied(&alt.to_string(), &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_link_popup_removed(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.link_popup_removed(&app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_link_popup_dismissed(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.link_popup_dismissed(&app2);
            }
        });
    }

    // NOTE: overlay-cursor-changed is intentionally NOT wired to the model.
    // Every caret/selection change is driven through handle_key / clicks /
    // handle_edited, which reproject and re-sync the overlay explicitly; the
    // overlay's own cursor-position notifications are echoes of that sync (and
    // arrive as transient anchor/cursor pairs), so applying them would corrupt
    // the selection.

    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_action(move |name| {
            let (mut save, mut export, mut open_dlg, mut save_as) = (false, false, false, false);
            if let Ok(mut c) = c.try_borrow_mut() {
                c.action(&name.to_string(), &app2);
                save = c.take_save_requested();
                export = c.take_export_requested();
                open_dlg = c.take_open_dialog_requested();
                save_as = c.take_save_as_requested();
            }
            if save {
                // invoke AFTER the borrow is dropped: the handler may borrow
                // the controller again (e.g. to read the source for saving)
                app2.invoke_editor_save_requested();
            }
            if export {
                app2.invoke_editor_export_html_requested();
            }
            if open_dlg {
                app2.invoke_editor_open_dialog_requested();
            }
            if save_as {
                app2.invoke_editor_save_as_requested();
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_content_width_changed(move |w| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.set_width(w);
                c.reproject(&app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_theme_changed(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.reproject(&app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_scrolled(move |dy, ctrl| {
            if let Ok(mut c) = c.try_borrow_mut() {
                if ctrl {
                    // Ctrl+wheel = zoom (web-editor convention)
                    let f = if dy > 0.0 { 1.15 } else { 1.0 / 1.15 };
                    c.zoom(f, &app2);
                } else {
                    c.scroll(dy as f32, &app2);
                }
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_scroll_thumb_dragged(move |dy, th, hh| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.scroll_thumb_dragged(dy as f32, th as f32, hh as f32, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_scroll_page(move |up| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.scroll_page(up, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_window_resized(move |w| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.set_width(w as f32 - 2.0);
                c.reproject(&app2);
            }
        });
    }
    {
        let c = controller.clone();
        let save_path = save_path.clone();
        let app3 = app.clone_strong();
        app.on_editor_save_requested(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                do_save(&app3, &mut c, &save_path);
            }
        });
    }
    {
        let app2 = app.clone_strong();
        let save_path_o = save_path.clone();
        app.on_editor_open_requested(move |path| {
            let p = std::path::PathBuf::from(path.to_string());
            match std::fs::read_to_string(&p) {
                Ok(content) => {
                    *save_path_o.borrow_mut() = Some(p.clone());
                    app2.set_document(slint::SharedString::from(content.as_str()));
                    app2.set_app_title(slint::SharedString::from(format!("{} — Slint Markdown", p.display()).as_str()));
                    println!("[open] {} bytes from {}", content.len(), p.display());
                }
                Err(e) => eprintln!("[open] {}: {e}", p.display()),
            }
        });
    }
    {
        // Ctrl+O: native open dialog (interactive app); headless harness prints
        let app2 = app.clone_strong();
        let save_path_d = save_path.clone();
        app.on_editor_open_dialog_requested(move || {
            if crate::headless::is_headless() {
                println!("[open-dialog] headless: no native dialog");
                return;
            }
            let picked = rfd::FileDialog::new()
                .add_filter("Markdown", &["md", "markdown", "txt"])
                .add_filter("All files", &["*"])
                .pick_file();
            if let Some(p) = picked {
                match std::fs::read_to_string(&p) {
                    Ok(content) => {
                        *save_path_d.borrow_mut() = Some(p.clone());
                        app2.set_document(slint::SharedString::from(content.as_str()));
                        app2.set_app_title(slint::SharedString::from(format!("{} — Slint Markdown", p.display()).as_str()));
                        println!("[open] {} bytes from {}", content.len(), p.display());
                    }
                    Err(e) => eprintln!("[open] {}: {e}", p.display()),
                }
            }
        });
    }
    {
        // Ctrl+Shift+S: native save-as dialog
        let c = controller.clone();
        let app2 = app.clone_strong();
        let save_path_s = save_path.clone();
        app.on_editor_save_as_requested(move || {
            if crate::headless::is_headless() {
                println!("[save-as] headless: no native dialog");
                return;
            }
            let target = rfd::FileDialog::new()
                .add_filter("Markdown", &["md", "markdown"])
                .set_file_name("document.md")
                .save_file();
            if let Some(p) = target {
                if let Ok(c) = c.try_borrow() {
                    let doc = c.ed.source();
                    match std::fs::write(&p, &doc) {
                        Ok(()) => {
                            *save_path_s.borrow_mut() = Some(p.clone());
                            app2.set_app_title(slint::SharedString::from(format!("{} — Slint Markdown", p.display()).as_str()));
                            println!("[save] {} bytes -> {}", doc.len(), p.display());
                        }
                        Err(e) => eprintln!("[save] failed to write {}: {e}", p.display()),
                    }
                }
            }
        });
    }
    {
        let c = controller.clone();
        let app3 = app.clone_strong();
        let save_path2 = save_path.clone();
        app.on_editor_export_html_requested(move || {
            if let Ok(c) = c.try_borrow() {
                let dark = app3.get_dark();
                let src = c.ed.source();
                let html = slint_markdown_core::html::render_html_ext(&src, dark);
                let target = save_path2
                    .borrow()
                    .clone()
                    .map(|p| p.with_extension("html"))
                    .unwrap_or_else(|| std::path::PathBuf::from("document.html"));
                match std::fs::write(&target, &html) {
                    Ok(()) => println!("[export-html] {} bytes -> {}", html.len(), target.display()),
                    Err(e) => eprintln!("[export-html] failed to write {}: {e}", target.display()),
                }
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_find_changed(move |t| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.find_set_query(&t.to_string(), &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_find_next(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.find_step(false, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_find_prev(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.find_step(true, &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_find_replace(move |t| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.find_replace(&t.to_string(), &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_find_replace_all(move |t| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.find_replace_all(&t.to_string(), &app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_find_close(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.find_close(&app2);
            }
        });
    }
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_document_synced(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                let doc = app2.get_document().to_string();
                if doc != c.ed.source() {
                    c.ed = slint_markdown_core::Editor::new(&doc);
                    c.mark_clean();
                    c.reproject(&app2);
                }
            }
        });
    }
    {
        // window title shows the file + a dirty bullet while there are unsaved
        // changes (desktop-editor convention)
        let app2 = app.clone_strong();
        let save_path_t = save_path.clone();
        app.on_editor_dirty_changed(move || {
            let dirty = app2.get_dirty();
            let path = save_path_t.borrow().clone();
            let title = match &path {
                Some(p) => format!("{}{} — Slint Markdown", if dirty { "● " } else { "" }, p.display()),
                None => {
                    if dirty {
                        "● Slint Markdown — native WYSIWYG bench".to_string()
                    } else {
                        "Slint Markdown — native WYSIWYG bench".to_string()
                    }
                }
            };
            app2.set_app_title(slint::SharedString::from(title.as_str()));
        });
    }

    {
        // desktop convention: closing with unsaved changes asks Save /
        // Discard / Cancel (native dialog; headless just closes)
        let app2 = app.clone_strong();
        let save_path2 = save_path.clone();
        let controller2 = controller.clone();
        app.window().on_close_requested(move || {
            if crate::headless::is_headless() {
                return slint::CloseRequestResponse::HideWindow;
            }
            let dirty = match controller2.borrow() {
                c => c.is_dirty(),
            };
            if !dirty {
                return slint::CloseRequestResponse::HideWindow;
            }
            let ans = rfd::MessageDialog::new()
                .set_title("Unsaved changes")
                .set_description("Save changes before closing?")
                .set_buttons(rfd::MessageButtons::YesNoCancel)
                .show();
            match ans {
                rfd::MessageDialogResult::Yes => {
                    if let Ok(mut c) = controller2.try_borrow_mut() {
                        do_save(&app2, &mut c, &save_path2);
                    }
                    slint::CloseRequestResponse::HideWindow
                }
                rfd::MessageDialogResult::No => slint::CloseRequestResponse::HideWindow,
                _ => slint::CloseRequestResponse::KeepWindowShown,
            }
        });
    }

    controller
}

/// Write the current document to `save_path` (or document.md), mark clean,
/// refresh. Shared by Ctrl+S and the close-with-unsaved-changes prompt.
fn do_save(app: &AppWindow, c: &mut crate::editor_view::Controller, save_path: &Rc<RefCell<Option<std::path::PathBuf>>>) {
    let doc = c.ed.source();
    let target = save_path
        .borrow()
        .clone()
        .unwrap_or_else(|| std::path::PathBuf::from("document.md"));
    let n = doc.len();
    match std::fs::write(&target, &doc) {
        Ok(()) => {
            c.mark_clean();
            c.reproject(app);
            println!("[save] {} bytes -> {}", n, target.display());
        }
        Err(e) => eprintln!("[save] failed to write {}: {e}", target.display()),
    }
}

pub fn run() -> Result<(), slint::PlatformError> {
    // optional CLI arg: a Markdown file to open; Ctrl+S writes back to it
    let file = std::env::args().nth(1);
    let app = AppWindow::new()?;
    // size + show BEFORE wiring so the controller's initial content width is
    // the real window width (otherwise layouts clamp to the 40px minimum)
    app.window().set_size(slint::WindowSize::Logical(slint::LogicalSize::new(920.0, 660.0)));
    let save_path = Rc::new(RefCell::new(file.clone().map(std::path::PathBuf::from)));
    if let Some(p) = &file {
        match std::fs::read_to_string(p) {
            Ok(content) => {
                app.set_document(slint::SharedString::from(content.as_str()));
                app.set_app_title(slint::SharedString::from(format!("{p} — Slint Markdown").as_str()));
            }
            Err(e) => eprintln!("[open] {}: {e} — starting with the demo document", p),
        }
    }
    app.show()?;
    let _controller = wire(&app, save_path);
    app.run()
}
