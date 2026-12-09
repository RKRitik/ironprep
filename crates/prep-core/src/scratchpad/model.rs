use crate::error::PrepError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use super::geometry::normalize_box;

pub const DEFAULT_CANVAS_ZOOM: f32 = 1.0;
pub const MIN_CANVAS_ZOOM: f32 = 0.25;
pub const MAX_CANVAS_ZOOM: f32 = 4.0;
pub const CANVAS_ZOOM_STEP: f32 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScratchColor {
    Default,
    Primary,
    Info,
    Success,
    Warning,
    Danger,
}

impl ScratchColor {
    pub const ALL: [Self; 6] = [
        Self::Default,
        Self::Primary,
        Self::Info,
        Self::Success,
        Self::Warning,
        Self::Danger,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Default => "Ink",
            Self::Primary => "Accent",
            Self::Info => "Blue",
            Self::Success => "Green",
            Self::Warning => "Amber",
            Self::Danger => "Red",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScratchStrokeWidth {
    Thin,
    Normal,
    Bold,
}

impl ScratchStrokeWidth {
    pub fn pixels(&self) -> f32 {
        match self {
            Self::Thin => 1.5,
            Self::Normal => 2.5,
            Self::Bold => 4.2,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Thin => "S",
            Self::Normal => "M",
            Self::Bold => "L",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Thin => Self::Normal,
            Self::Normal => Self::Bold,
            Self::Bold => Self::Thin,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScratchPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ScratchKind {
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        #[serde(default)]
        filled: bool,
    },
    Ellipse {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        #[serde(default)]
        filled: bool,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Arrow {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Pen {
        points: Vec<ScratchPoint>,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        #[serde(default = "default_text_size")]
        font_size: f32,
    },
}

fn default_text_size() -> f32 {
    15.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScratchElement {
    pub id: u64,
    pub kind: ScratchKind,
    pub color: ScratchColor,
    pub stroke_width: ScratchStrokeWidth,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScratchpadViewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
}

impl Default for ScratchpadViewport {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: DEFAULT_CANVAS_ZOOM,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScratchpadDocument {
    pub version: u32,
    pub next_id: u64,
    pub viewport: ScratchpadViewport,
    pub elements: Vec<ScratchElement>,
}

impl Default for ScratchpadDocument {
    fn default() -> Self {
        Self {
            version: 1,
            next_id: 1,
            viewport: ScratchpadViewport::default(),
            elements: Vec::new(),
        }
    }
}

impl ScratchpadDocument {
    pub fn push_element(
        &mut self,
        kind: ScratchKind,
        color: ScratchColor,
        stroke_width: ScratchStrokeWidth,
    ) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.elements.push(ScratchElement {
            id,
            kind,
            color,
            stroke_width,
        });
        id
    }

    pub fn hit_topmost(&self, wx: f32, wy: f32, tolerance: f32) -> Option<u64> {
        self.elements
            .iter()
            .rev()
            .find(|el| el.hit_test(wx, wy, tolerance))
            .map(|el| el.id)
    }

    pub fn translate_element(&mut self, id: u64, dx: f32, dy: f32) -> bool {
        if let Some(el) = self.elements.iter_mut().find(|e| e.id == id) {
            el.translate(dx, dy);
            true
        } else {
            false
        }
    }

    pub fn remove_element(&mut self, id: u64) -> bool {
        let before = self.elements.len();
        self.elements.retain(|el| el.id != id);
        self.elements.len() != before
    }

    pub fn sanitized(mut self) -> Self {
        self.version = 1;
        if !self.viewport.pan_x.is_finite() {
            self.viewport.pan_x = 0.0;
        }
        if !self.viewport.pan_y.is_finite() {
            self.viewport.pan_y = 0.0;
        }
        if !self.viewport.zoom.is_finite() {
            self.viewport.zoom = DEFAULT_CANVAS_ZOOM;
        }
        self.viewport.zoom = self.viewport.zoom.clamp(MIN_CANVAS_ZOOM, MAX_CANVAS_ZOOM);

        self.elements.retain_mut(|el| match &mut el.kind {
            ScratchKind::Rect {
                x,
                y,
                width,
                height,
                ..
            }
            | ScratchKind::Ellipse {
                x,
                y,
                width,
                height,
                ..
            } => {
                if !x.is_finite() || !y.is_finite() || !width.is_finite() || !height.is_finite() {
                    return false;
                }
                let (x0, y0, x1, y1) = normalize_box(*x, *y, *x + *width, *y + *height);
                *x = x0;
                *y = y0;
                *width = x1 - x0;
                *height = y1 - y0;
                *width >= 2.0 && *height >= 2.0
            }
            ScratchKind::Line { x1, y1, x2, y2 } | ScratchKind::Arrow { x1, y1, x2, y2 } => {
                x1.is_finite() && y1.is_finite() && x2.is_finite() && y2.is_finite()
            }
            ScratchKind::Pen { points } => {
                points.retain(|p| p.x.is_finite() && p.y.is_finite());
                !points.is_empty()
            }
            ScratchKind::Text {
                x,
                y,
                text,
                font_size,
            } => {
                if !x.is_finite() || !y.is_finite() || !font_size.is_finite() {
                    return false;
                }
                *font_size = font_size.clamp(10.0, 48.0);
                !text.trim().is_empty()
            }
        });

        let max_id = self.elements.iter().map(|e| e.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(max_id + 1);
        self
    }
}

pub fn scratchpad_file_path(workspace_root: &Path, slug: &str) -> PathBuf {
    let safe_slug: String = slug
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = safe_slug.trim_matches('-');
    let name = if trimmed.is_empty() {
        "default"
    } else {
        trimmed
    };
    workspace_root
        .join("scratchpad")
        .join(format!("{name}.json"))
}

pub fn load_scratchpad(workspace_root: &Path, slug: &str) -> ScratchpadDocument {
    let path = scratchpad_file_path(workspace_root, slug);
    let Ok(raw) = fs::read_to_string(path) else {
        return ScratchpadDocument::default();
    };
    serde_json::from_str::<ScratchpadDocument>(&raw)
        .map(ScratchpadDocument::sanitized)
        .unwrap_or_default()
}

pub fn save_scratchpad(
    workspace_root: &Path,
    slug: &str,
    doc: &ScratchpadDocument,
) -> Result<(), PrepError> {
    let path = scratchpad_file_path(workspace_root, slug);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let clean = doc.clone().sanitized();
    let raw = serde_json::to_string_pretty(&clean)
        .map_err(|e| PrepError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
    fs::write(path, raw)?;
    Ok(())
}
