// Copyright © 2026 Don-Moahskarton
// SPDX-License-Identifier: MIT

//! Minimal gallery viewer for the `MarkdownEditor` widget: instantiates the
//! library's host window, wires the widget callbacks to the controller, and
//! provides the system clipboard through the public `Window` API.

use slint::language::{DragAction, EventResult};
use slint::{CloseRequestResponse, ComponentHandle, SharedString};
use slint_markdown_widgets::controller::Controller;
use slint_markdown_widgets::MarkdownEditorWindow;
use std::cell::RefCell;
use std::rc::Rc;

fn main() -> Result<(), slint::PlatformError> {
    let app = MarkdownEditorWindow::new()?;
    let _controller = wire(&app);
    app.run()
}

fn wire(app: &MarkdownEditorWindow) -> Rc<RefCell<Controller>> {
    let app = app.clone_strong();
    let scale = app.window().scale_factor();
    let mut width = app.window().size().width as f32 / scale - 2.0;
    if width < 200.0 {
        // window not laid out yet: content-width-changed corrects this on first layout
        width = 918.0;
    }
    // Lay out with the same font collection Slint itself renders with, so
    // parley metrics and painted glyphs agree.
    let collection = slint::fontique_013::shared_collection();
    let font_context = parley::FontContext { collection, source_cache: Default::default() };
    let controller = Rc::new(RefCell::new(Controller::with_engine(
        &app.get_document().to_string(),
        width,
        i_slint_markdown::layout::LayoutEngine::with_font_context(font_context),
    )));
    controller.borrow_mut().reproject(&app);

    // Host-provided clipboard, via the public Window API.
    {
        let app2 = app.clone_strong();
        app.on_editor_clipboard_write(move |text| {
            app2.window().set_clipboard_text(&text.to_string());
        });
    }
    {
        let app2 = app.clone_strong();
        app.on_editor_clipboard_read(move || -> SharedString {
            SharedString::from(app2.window().clipboard_text().unwrap_or_default().as_str())
        });
    }
    app.on_editor_clipboard_read_image(|| SharedString::new());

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
        app.on_editor_content_double_clicked(move |x, y| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.double_click_at(x as f32, y as f32, &app2);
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
        app.on_editor_deco_clicked(move |index, payload| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.deco_click(index, &payload.to_string(), &app2);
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
                app2.invoke_editor_open_requested(SharedString::from(p.to_string_lossy().as_ref()));
            }
            DragAction::Copy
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
            match c.try_borrow_mut() {
                Ok(mut c) => c.handle_key(&ev, &app2),
                Err(_) => EventResult::Reject,
            }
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
    {
        let c = controller.clone();
        let app2 = app.clone_strong();
        app.on_editor_action(move |name| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.action(&name.to_string(), &app2);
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
        app.on_editor_window_resized(move |w| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.set_width(w as f32 - 2.0);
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
        app.on_editor_find_options_changed(move || {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.find_match_case = app2.get_editor_find_case();
                c.find_whole_word = app2.get_editor_find_word();
                c.reproject(&app2);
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
                    c.ed = i_slint_markdown::Editor::new(&doc);
                    c.mark_clean();
                    c.reproject(&app2);
                }
            }
        });
    }
    {
        // File open via drag & drop of a .md file (std::fs only).
        let app2 = app.clone_strong();
        app.on_editor_open_requested(move |path| {
            let p = std::path::PathBuf::from(path.to_string());
            match std::fs::read_to_string(&p) {
                Ok(content) => {
                    app2.set_document(SharedString::from(content.as_str()));
                    app2.set_app_title(SharedString::from(format!("{} — Markdown Editor", p.display()).as_str()));
                }
                Err(e) => eprintln!("[open] {}: {e}", p.display()),
            }
        });
    }
    {
        // Ctrl+S writes the source next to nothing: a plain document.md in the cwd.
        let c = controller.clone();
        app.on_editor_save_requested(move || {
            if let Ok(c) = c.try_borrow() {
                let doc = c.ed.source();
                if let Err(e) = std::fs::write("document.md", &doc) {
                    eprintln!("[save] {e}");
                }
            }
        });
    }
    {
        let c = controller.clone();
        let app3 = app.clone_strong();
        app.on_editor_export_html_requested(move || {
            if let Ok(c) = c.try_borrow() {
                let html = i_slint_markdown::html::render_html_ext(&c.ed.source(), app3.get_dark());
                if let Err(e) = std::fs::write("document.html", &html) {
                    eprintln!("[export-html] {e}");
                }
            }
        });
    }
    {
        let app2 = app.clone_strong();
        app.on_editor_dirty_changed(move || {
            let dirty = app2.get_dirty();
            app2.set_app_title(SharedString::from(if dirty {
                "● Markdown Editor"
            } else {
                "Markdown Editor"
            }));
        });
    }
    {
        app.window().on_close_requested(|| CloseRequestResponse::HideWindow);
    }

    controller
}
