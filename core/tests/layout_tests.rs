//! Layout tests: conceal/display mapping, caret geometry, hit-testing,
//! vertical movement, and the per-keystroke performance budget.

use slint_markdown_core::doc::Selection;
use slint_markdown_core::layout::*;
use slint_markdown_core::parse::parse;
use std::time::Instant;

#[test]
fn display_text_conceals_markers_even_on_caret_line() {
    let src = "hello **world**!\n";
    let parsed = parse(src);
    let mut eng = LayoutEngine::new();
    let font = FontSpec::sans(14.0);
    let dt = eng.with_block(src, &parsed, 0, 400.0, &font, None, |bl| bl.display_text.clone());
    assert_eq!(dt, "hello world!");
    // fully rendered even while editing inside the construct
    let caret = src.find("world").unwrap() + 2;
    let dt2 = eng.with_block(src, &parsed, 0, 400.0, &font, Some(caret), |bl| bl.display_text.clone());
    assert_eq!(dt2, "hello world!");
}

#[test]
fn display_source_map_round_trips_on_visible_offsets() {
    let src = "a **b _c_** d `e` [f](u)\n";
    let parsed = parse(src);
    let mut eng = LayoutEngine::new();
    let font = FontSpec::sans(14.0);
    for caret in [None, Some(3), Some(src.len() - 2)] {
        eng.with_block(src, &parsed, 0, 500.0, &font, caret, |bl| {
            let bstart = parsed.blocks[0].range.start;
            for (di, _) in bl.display_text.char_indices() {
                let s = bl.to_src(di, bstart);
                let d2 = bl.to_disp(s, bstart);
                let s2 = bl.to_src(d2, bstart);
                assert_eq!(s, s2, "map round-trip at disp {di} caret {caret:?}");
            }
            for m in &parsed.blocks[0].markers {
                let d = bl.to_disp(m.range.start, bstart);
                assert!(d <= bl.display_text.len());
            }
        });
    }
}

#[test]
fn caret_rect_and_hit_test_agree() {
    let src = "hello **world** this is a longer line\n";
    let parsed = parse(src);
    let mut eng = LayoutEngine::new();
    let font = FontSpec::sans(14.0);
    let caret = src.find("world").unwrap() + 3;
    let (rect, hit) = eng.with_block(src, &parsed, 0, 300.0, &font, Some(caret), |bl| {
        let bstart = parsed.blocks[0].range.start;
        let (x, y, w, h) = bl.caret_rect(caret, bstart);
        let hit = bl.hit(x + 0.5, y + h / 2.0, bstart);
        ((x, y, w, h), hit)
    });
    let (x, y, w, h) = rect;
    assert!(h > 5.0 && h < 60.0);
    assert!(x >= 0.0 && x < 300.0);
    let diff = (hit as isize - caret as isize).abs();
    assert!(diff <= 2, "hit {hit} vs caret {caret} (rect {x},{y},{w},{h})");
}

#[test]
fn heading_renders_bigger_and_conceals_marker() {
    let src = "# Title\n\npara\n";
    let parsed = parse(src);
    let mut eng = LayoutEngine::new();
    let font = FontSpec::sans(14.0);
    let (hh, htext) = eng.with_block(src, &parsed, 0, 400.0, &font, None, |bl| (bl.height, bl.display_text.clone()));
    let ph = eng.with_block(src, &parsed, 2, 400.0, &font, None, |bl| bl.height);
    assert!(hh > ph, "h1 line taller than paragraph line ({hh} vs {ph})");
    assert!(htext.contains("Title"));
    assert!(!htext.contains('#'), "heading marker concealed");
}

#[test]
fn code_block_uses_mono_and_conceals_fences() {
    let src = "```rust\nlet x = 1;\n```\n";
    let parsed = parse(src);
    let mut eng = LayoutEngine::new();
    let font = FontSpec::sans(14.0);
    let (dt, fam) = eng.with_block(src, &parsed, 0, 400.0, &font, None, |bl| (bl.display_text.clone(), bl.font.family.clone()));
    assert!(dt.contains("let x = 1;"));
    assert!(!dt.contains("```"), "fences concealed when caret outside");
    assert_eq!(fam, "monospace");
}

#[test]
fn move_vertical_across_blocks() {
    let src = "first line\n\nsecond line\n";
    let parsed = parse(src);
    let mut eng = LayoutEngine::new();
    let font = FontSpec::sans(14.0);
    let blocks = parsed.blocks.clone();
    eng.with_all(src, &parsed, &font, None, &|_b: &slint_markdown_core::model::Block| 400.0, |layouts| {
        let mut sel = Selection::caret(2);
        move_vertical(&layouts, &blocks, src, &mut sel, false, false);
        assert!(sel.head >= 11 && sel.head <= 12, "down lands on the blank line, head={}", sel.head);
        move_vertical(&layouts, &blocks, src, &mut sel, false, false);
        assert!(blocks[2].contains(sel.head) && sel.head >= 12, "down again into second paragraph, head={}", sel.head);
        move_vertical(&layouts, &blocks, src, &mut sel, true, false);
        assert!(sel.head >= 11 && sel.head <= 12, "up onto the blank line, head={}", sel.head);
        move_vertical(&layouts, &blocks, src, &mut sel, true, false);
        assert!(sel.head < 11, "up into first paragraph, head={}", sel.head);
    });
}

#[test]
fn perf_budget_parse_and_layout() {
    let mut src = String::new();
    for i in 0..300 {
        src.push_str(&format!("# Section {i}\n\nSome **bold** and *italic* text with a [link](https://example.com/{i}) and `code`.\n\n- item one\n- item two\n\n> a quote\n\n```rust\nfn f{i}() {{}}\n```\n\n"));
    }
    let t0 = Instant::now();
    let parsed = parse(&src);
    let t_parse = t0.elapsed();
    assert!(parsed.blocks.len() > 1000);
    let mut eng = LayoutEngine::new();
    let font = FontSpec::sans(14.0);
    let t1 = Instant::now();
    eng.layout_all(&src, &parsed, &font, None, &|_b: &slint_markdown_core::model::Block| 600.0);
    let t_layout = t1.elapsed();
    println!("parse {t_parse:?} ({} bytes, {} blocks), layout {t_layout:?}", src.len(), parsed.blocks.len());
    // debug-build bounds; release is ~20x faster (plan §7: a few ms)
    assert!(t_parse.as_millis() < 250, "parse too slow: {t_parse:?}");
    assert!(t_layout.as_millis() < 2500, "layout too slow: {t_layout:?}");
}

#[test]
fn soft_breaks_render_as_continuation_hard_breaks_keep_line_break() {
    let parsed = parse("line one\nline two\n\npara\n");
    let mut eng = LayoutEngine::new();
    let font = FontSpec::sans(14.0);
    // find the paragraph block spanning both source lines
    let pi = parsed.blocks.iter().position(|b| b.range.start == 0).unwrap();
    let dt = eng.with_block("line one\nline two\n\npara\n", &parsed, pi, 400.0, &font, None, |bl| bl.display_text.clone());
    assert!(dt.contains("line one line two"), "soft break joins with a space: {dt:?}");
    assert!(!dt.contains("line one\n"), "no raw newline in display: {dt:?}");
    // hard break (two trailing spaces) keeps the line break
    let src2 = "aaa  \nbbb\n";
    let p2 = parse(src2);
    let dt2 = eng.with_block(src2, &p2, 0, 400.0, &font, None, |bl| bl.display_text.clone());
    assert!(dt2.contains("aaa\nbbb") || dt2.contains("aaa \nbbb"), "hard break preserved: {dt2:?}");
}
