use crate::error::PrepError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

pub const DEFAULT_ZOOM: f32 = 1.0;
pub const MIN_ZOOM: f32 = 0.70;
pub const MAX_ZOOM: f32 = 1.80;
pub const ZOOM_STEP: f32 = 0.10;

pub const DEFAULT_PANE_ORDER: [MainPaneKind; 3] = [
    MainPaneKind::Sidebar,
    MainPaneKind::Prompt,
    MainPaneKind::Workspace,
];
pub const DEFAULT_PANE_SIZES: [f32; 3] = [280.0, 460.0, 540.0];
pub const DEFAULT_SQL_SPLIT_SIZES: [f32; 2] = [280.0, 260.0];
pub const DEFAULT_DSA_SPLIT_SIZES: [f32; 2] = [360.0, 280.0];
pub const DEFAULT_PROMPT_SPLIT_SIZES: [f32; 2] = [380.0, 320.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MainPaneKind {
    Sidebar,
    Prompt,
    Workspace,
}

impl MainPaneKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Sidebar => "Problems",
            Self::Prompt => "Prompt",
            Self::Workspace => "Workspace",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowBoundsConfig {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceLayout {
    pub version: u32,
    pub zoom: f32,
    pub window: Option<WindowBoundsConfig>,
    pub pane_order: [MainPaneKind; 3],
    pub pane_sizes: [f32; 3],
    pub sql_split_sizes: [f32; 2],
    pub dsa_split_sizes: [f32; 2],
    pub prompt_split_sizes: [f32; 2],
}

impl Default for WorkspaceLayout {
    fn default() -> Self {
        Self {
            version: 1,
            zoom: DEFAULT_ZOOM,
            window: None,
            pane_order: DEFAULT_PANE_ORDER,
            pane_sizes: DEFAULT_PANE_SIZES,
            sql_split_sizes: DEFAULT_SQL_SPLIT_SIZES,
            dsa_split_sizes: DEFAULT_DSA_SPLIT_SIZES,
            prompt_split_sizes: DEFAULT_PROMPT_SPLIT_SIZES,
        }
    }
}

impl WorkspaceLayout {
    /// Clamps numeric fields and repairs invalid pane permutations.
    pub fn sanitized(mut self) -> Self {
        self.version = 1;
        if !self.zoom.is_finite() {
            self.zoom = DEFAULT_ZOOM;
        }
        self.zoom = (self.zoom.clamp(MIN_ZOOM, MAX_ZOOM) * 100.0).round() / 100.0;

        let unique: HashSet<MainPaneKind> = self.pane_order.iter().copied().collect();
        if unique.len() != 3 {
            self.pane_order = DEFAULT_PANE_ORDER;
            self.pane_sizes = DEFAULT_PANE_SIZES;
        }

        for size in &mut self.pane_sizes {
            if !size.is_finite() {
                *size = 280.0;
            }
            *size = size.clamp(120.0, 2400.0);
        }

        for size in &mut self.sql_split_sizes {
            if !size.is_finite() {
                *size = 260.0;
            }
            *size = size.clamp(100.0, 2400.0);
        }

        for size in &mut self.dsa_split_sizes {
            if !size.is_finite() {
                *size = 280.0;
            }
            *size = size.clamp(100.0, 2400.0);
        }

        for size in &mut self.prompt_split_sizes {
            if !size.is_finite() {
                *size = 320.0;
            }
            *size = size.clamp(140.0, 2400.0);
        }

        if let Some(win) = &mut self.window {
            if !win.x.is_finite() {
                win.x = 80.0;
            }
            if !win.y.is_finite() {
                win.y = 80.0;
            }
            if !win.width.is_finite() {
                win.width = 1280.0;
            }
            if !win.height.is_finite() {
                win.height = 800.0;
            }
            win.width = win.width.clamp(640.0, 7680.0);
            win.height = win.height.clamp(480.0, 4320.0);
        }

        self
    }

    pub fn size_for_pane(&self, kind: MainPaneKind) -> f32 {
        self.pane_order
            .iter()
            .position(|&k| k == kind)
            .map(|ix| self.pane_sizes[ix])
            .unwrap_or_else(|| match kind {
                MainPaneKind::Sidebar => DEFAULT_PANE_SIZES[0],
                MainPaneKind::Prompt => DEFAULT_PANE_SIZES[1],
                MainPaneKind::Workspace => DEFAULT_PANE_SIZES[2],
            })
    }

    /// Moves a pane from `from_ix` to `to_ix`, keeping each pane's width paired with it.
    pub fn move_pane(&mut self, from_ix: usize, to_ix: usize) -> bool {
        if from_ix >= 3 || to_ix >= 3 || from_ix == to_ix {
            return false;
        }
        let kind = self.pane_order[from_ix];
        let size = self.pane_sizes[from_ix];

        if from_ix < to_ix {
            for i in from_ix..to_ix {
                self.pane_order[i] = self.pane_order[i + 1];
                self.pane_sizes[i] = self.pane_sizes[i + 1];
            }
        } else {
            for i in (to_ix + 1..=from_ix).rev() {
                self.pane_order[i] = self.pane_order[i - 1];
                self.pane_sizes[i] = self.pane_sizes[i - 1];
            }
        }

        self.pane_order[to_ix] = kind;
        self.pane_sizes[to_ix] = size;
        true
    }
}

pub fn load_layout(workspace_root: &Path) -> WorkspaceLayout {
    let path = workspace_root.join("layout.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return WorkspaceLayout::default();
    };
    serde_json::from_str::<WorkspaceLayout>(&raw)
        .map(WorkspaceLayout::sanitized)
        .unwrap_or_default()
}

pub fn save_layout(workspace_root: &Path, layout: &WorkspaceLayout) -> Result<(), PrepError> {
    fs::create_dir_all(workspace_root)?;
    let sanitized = layout.clone().sanitized();
    let raw = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| PrepError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
    fs::write(workspace_root.join("layout.json"), raw)?;
    Ok(())
}
