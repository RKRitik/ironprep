use prep_core::layout::{
    DEFAULT_ZOOM, MainPaneKind, WindowBoundsConfig, WorkspaceLayout, load_layout, save_layout,
};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

// ============================================================================
// FAILURE-FIRST TESTS: Corrupt files, out-of-range zoom/bounds, invalid order
// ============================================================================

#[test]
fn load_layout_returns_defaults_when_file_missing_or_corrupt() {
    let tmp = TempDir::new().unwrap();

    let missing = load_layout(tmp.path());
    assert_eq!(missing, WorkspaceLayout::default());

    fs::write(tmp.path().join("layout.json"), "{ invalid json !!!").unwrap();
    let corrupt = load_layout(tmp.path());
    assert_eq!(corrupt, WorkspaceLayout::default());
}

#[test]
fn sanitized_layout_repairs_duplicate_or_missing_panes() {
    let broken = WorkspaceLayout {
        pane_order: [
            MainPaneKind::Workspace,
            MainPaneKind::Workspace,
            MainPaneKind::Sidebar,
        ],
        ..Default::default()
    };

    let repaired = broken.sanitized();
    assert_eq!(
        repaired.pane_order,
        [
            MainPaneKind::Sidebar,
            MainPaneKind::Prompt,
            MainPaneKind::Workspace
        ]
    );
}

#[test]
fn sanitized_layout_clamps_zoom_window_and_pane_sizes() {
    let extreme = WorkspaceLayout {
        zoom: 9.5,
        window: Some(WindowBoundsConfig {
            x: 10.0,
            y: 20.0,
            width: 120.0,
            height: 80.0,
            maximized: false,
        }),
        pane_sizes: [10.0, 20.0, 30.0],
        sql_split_sizes: [5.0, 5.0],
        dsa_split_sizes: [10.0, 9999.0],
        ..Default::default()
    };

    let safe = extreme.sanitized();
    assert!((safe.zoom - 1.8).abs() < f32::EPSILON);

    let win = safe.window.unwrap();
    assert!(win.width >= 640.0);
    assert!(win.height >= 480.0);
    assert!(safe.pane_sizes.iter().all(|&s| s >= 120.0));
    assert!(safe.sql_split_sizes.iter().all(|&s| s >= 100.0));
    assert!(safe.dsa_split_sizes.iter().all(|&s| s >= 100.0));

    let tiny_zoom = WorkspaceLayout {
        zoom: 0.05,
        ..Default::default()
    }
    .sanitized();
    assert!((tiny_zoom.zoom - 0.70).abs() < f32::EPSILON);
    assert!((WorkspaceLayout::default().zoom - DEFAULT_ZOOM).abs() < f32::EPSILON);
}

// ============================================================================
// E2E TEST: Window bounds, zoom, pane reorder & split persistence + artifact
// ============================================================================

#[test]
fn e2e_layout_persists_window_zoom_reorder_and_splits() {
    let tmp = TempDir::new().unwrap();
    let ws_root = tmp.path().join("user_workspace");

    let custom = WorkspaceLayout {
        version: 1,
        zoom: 1.2,
        window: Some(WindowBoundsConfig {
            x: 140.0,
            y: 90.0,
            width: 1520.0,
            height: 920.0,
            maximized: false,
        }),
        pane_order: [
            MainPaneKind::Workspace,
            MainPaneKind::Prompt,
            MainPaneKind::Sidebar,
        ],
        pane_sizes: [640.0, 480.0, 310.0],
        sql_split_sizes: [340.0, 280.0],
        dsa_split_sizes: [410.0, 300.0],
        prompt_split_sizes: [400.0, 340.0],
    };

    save_layout(&ws_root, &custom).expect("save_layout should create dir and write layout.json");
    assert!(ws_root.join("layout.json").exists());

    let loaded = load_layout(&ws_root);
    assert_eq!(loaded, custom.sanitized());

    // Emit verifiable artifact
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_layout_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let summary = serde_json::json!({
        "status": "PASS",
        "loaded_zoom": loaded.zoom,
        "pane_order": loaded.pane_order,
        "pane_sizes": loaded.pane_sizes,
        "window": loaded.window,
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}
