use prep_core::scratchpad::{
    DEFAULT_CANVAS_ZOOM, MAX_CANVAS_ZOOM, MIN_CANVAS_ZOOM, ScratchColor, ScratchElement,
    ScratchKind, ScratchPoint, ScratchStrokeWidth, ScratchpadDocument, ScratchpadViewport,
    load_scratchpad, save_scratchpad,
};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

// ============================================================================
// FAILURE-FIRST TESTS: Corrupt JSON, extreme values, empty strokes, bad slugs
// ============================================================================

#[test]
fn load_scratchpad_returns_default_when_missing_or_corrupt() {
    let tmp = TempDir::new().unwrap();

    let missing = load_scratchpad(tmp.path(), "001-two-sum");
    assert_eq!(missing, ScratchpadDocument::default());

    let dir = tmp.path().join("scratchpad");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("001-two-sum.json"), "{ broken json !").unwrap();

    let corrupt = load_scratchpad(tmp.path(), "001-two-sum");
    assert_eq!(corrupt, ScratchpadDocument::default());
}

#[test]
fn sanitized_scratchpad_clamps_zoom_fixes_next_id_and_drops_empty_items() {
    let mut doc = ScratchpadDocument {
        version: 99,
        next_id: 1,
        viewport: ScratchpadViewport {
            pan_x: f32::NAN,
            pan_y: 42.0,
            zoom: 12.0,
        },
        elements: vec![
            ScratchElement {
                id: 5,
                kind: ScratchKind::Pen { points: vec![] },
                color: ScratchColor::Primary,
                stroke_width: ScratchStrokeWidth::Normal,
            },
            ScratchElement {
                id: 8,
                kind: ScratchKind::Text {
                    x: 10.0,
                    y: 20.0,
                    text: "   ".to_string(),
                    font_size: 16.0,
                },
                color: ScratchColor::Default,
                stroke_width: ScratchStrokeWidth::Thin,
            },
            ScratchElement {
                id: 12,
                kind: ScratchKind::Rect {
                    x: 100.0,
                    y: 80.0,
                    width: -40.0,
                    height: -20.0,
                    filled: true,
                },
                color: ScratchColor::Info,
                stroke_width: ScratchStrokeWidth::Bold,
            },
        ],
    };

    doc = doc.sanitized();
    assert_eq!(doc.version, 1);
    assert!((doc.viewport.zoom - MAX_CANVAS_ZOOM).abs() < f32::EPSILON);
    assert_eq!(doc.viewport.pan_x, 0.0);
    assert_eq!(doc.elements.len(), 1);
    assert!(doc.next_id > 12);

    // Negative rectangle dimensions should normalize to positive size from top-left
    if let ScratchKind::Rect {
        x,
        y,
        width,
        height,
        ..
    } = &doc.elements[0].kind
    {
        assert_eq!(*x, 60.0);
        assert_eq!(*y, 60.0);
        assert_eq!(*width, 40.0);
        assert_eq!(*height, 20.0);
    } else {
        panic!("expected normalized Rect element");
    }

    let min_zoom = ScratchpadDocument {
        viewport: ScratchpadViewport {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 0.01,
        },
        ..Default::default()
    }
    .sanitized();
    assert!((min_zoom.viewport.zoom - MIN_CANVAS_ZOOM).abs() < f32::EPSILON);
    assert!(
        (ScratchpadDocument::default().viewport.zoom - DEFAULT_CANVAS_ZOOM).abs() < f32::EPSILON
    );
}

#[test]
fn hit_test_handles_rect_ellipse_arrow_pen_text_and_zero_length_segments() {
    let rect = ScratchElement {
        id: 1,
        kind: ScratchKind::Rect {
            x: 10.0,
            y: 10.0,
            width: 100.0,
            height: 60.0,
            filled: false,
        },
        color: ScratchColor::Default,
        stroke_width: ScratchStrokeWidth::Normal,
    };
    assert!(rect.hit_test(11.0, 40.0, 6.0));
    assert!(!rect.hit_test(200.0, 200.0, 6.0));

    let zero_line = ScratchElement {
        id: 2,
        kind: ScratchKind::Arrow {
            x1: 50.0,
            y1: 50.0,
            x2: 50.0,
            y2: 50.0,
        },
        color: ScratchColor::Primary,
        stroke_width: ScratchStrokeWidth::Normal,
    };
    assert!(zero_line.hit_test(52.0, 52.0, 6.0));
    assert!(!zero_line.hit_test(90.0, 90.0, 6.0));

    let ellipse = ScratchElement {
        id: 3,
        kind: ScratchKind::Ellipse {
            x: 100.0,
            y: 100.0,
            width: 80.0,
            height: 40.0,
            filled: true,
        },
        color: ScratchColor::Success,
        stroke_width: ScratchStrokeWidth::Normal,
    };
    assert!(ellipse.hit_test(140.0, 120.0, 6.0));
    assert!(!ellipse.hit_test(101.0, 101.0, 1.0));

    let pen = ScratchElement {
        id: 4,
        kind: ScratchKind::Pen {
            points: vec![
                ScratchPoint { x: 0.0, y: 0.0 },
                ScratchPoint { x: 40.0, y: 40.0 },
            ],
        },
        color: ScratchColor::Warning,
        stroke_width: ScratchStrokeWidth::Thin,
    };
    assert!(pen.hit_test(20.0, 22.0, 6.0));
    assert!(!pen.hit_test(20.0, 80.0, 6.0));
}

#[test]
fn save_scratchpad_sanitizes_slug_against_path_traversal() {
    let tmp = TempDir::new().unwrap();
    let doc = ScratchpadDocument::default();
    save_scratchpad(tmp.path(), "../../evil-slug", &doc)
        .expect("sanitized slug should write safely under scratchpad/");

    assert!(!tmp.path().join("evil-slug.json").exists());
    let entries: Vec<_> = fs::read_dir(tmp.path().join("scratchpad"))
        .unwrap()
        .filter_map(Result::ok)
        .collect();
    assert_eq!(entries.len(), 1);
}

// ============================================================================
// E2E TEST: Full drawing workflow, geometry transforms, per-problem saving
// ============================================================================

#[test]
fn e2e_scratchpad_draw_move_erase_and_persist_per_problem() {
    let tmp = TempDir::new().unwrap();
    let ws_root = tmp.path().join("user_workspace");

    let mut doc = ScratchpadDocument::default();
    let box_id = doc.push_element(
        ScratchKind::Rect {
            x: 24.0,
            y: 24.0,
            width: 140.0,
            height: 64.0,
            filled: true,
        },
        ScratchColor::Primary,
        ScratchStrokeWidth::Normal,
    );
    let node_id = doc.push_element(
        ScratchKind::Ellipse {
            x: 240.0,
            y: 24.0,
            width: 72.0,
            height: 72.0,
            filled: false,
        },
        ScratchColor::Success,
        ScratchStrokeWidth::Bold,
    );
    let arrow_id = doc.push_element(
        ScratchKind::Arrow {
            x1: 164.0,
            y1: 56.0,
            x2: 240.0,
            y2: 56.0,
        },
        ScratchColor::Info,
        ScratchStrokeWidth::Normal,
    );
    let _note_id = doc.push_element(
        ScratchKind::Text {
            x: 36.0,
            y: 44.0,
            text: "HashMap<num, idx>".to_string(),
            font_size: 14.0,
        },
        ScratchColor::Default,
        ScratchStrokeWidth::Thin,
    );
    let _sketch_id = doc.push_element(
        ScratchKind::Pen {
            points: vec![
                ScratchPoint { x: 10.0, y: 120.0 },
                ScratchPoint { x: 40.0, y: 135.0 },
                ScratchPoint { x: 95.0, y: 125.0 },
            ],
        },
        ScratchColor::Warning,
        ScratchStrokeWidth::Thin,
    );

    // Hit test selects topmost element, translates it, then erases another
    assert_eq!(doc.hit_topmost(200.0, 56.0, 6.0), Some(arrow_id));
    assert!(doc.translate_element(box_id, 16.0, 12.0));
    assert!(doc.remove_element(node_id));

    doc.viewport.pan_x = -32.5;
    doc.viewport.pan_y = 18.0;
    doc.viewport.zoom = 1.25;

    save_scratchpad(&ws_root, "001-two-sum", &doc).expect("save should succeed");
    assert!(ws_root.join("scratchpad").join("001-two-sum.json").exists());

    // Another problem stays completely independent
    let other = load_scratchpad(&ws_root, "001-nobel-aggregates");
    assert!(other.elements.is_empty());

    let reloaded = load_scratchpad(&ws_root, "001-two-sum");
    assert_eq!(reloaded, doc.clone().sanitized());
    assert_eq!(reloaded.elements.len(), 4);

    // Emit verifiable artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target")
        .join("e2e_scratchpad_report.json");
    let raw = serde_json::to_string_pretty(&reloaded).unwrap();
    fs::write(&artifact_path, raw).expect("artifact write should succeed");
    assert!(artifact_path.exists());
}
