use gpui::{Hsla, rgb};
use prep_core::model::ArchNodeKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy)]
pub struct IronTheme {
    pub mode: ThemeMode,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub primary_container: Hsla,
    pub on_primary_container: Hsla,
    pub background: Hsla,
    pub surface_low: Hsla,
    pub surface: Hsla,
    pub surface_high: Hsla,
    pub on_surface: Hsla,
    pub on_surface_variant: Hsla,
    pub border: Hsla,
    pub success: Hsla,
    pub success_container: Hsla,
    pub warning: Hsla,
    pub warning_container: Hsla,
    pub error: Hsla,
    pub error_container: Hsla,
}

impl IronTheme {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            primary: rgb(0x4D8EFF).into(),
            on_primary: rgb(0x041630).into(),
            primary_container: rgb(0x162A4A).into(),
            on_primary_container: rgb(0xADC6FF).into(),
            background: rgb(0x0D1016).into(),
            surface_low: rgb(0x131720).into(),
            surface: rgb(0x1B212E).into(),
            surface_high: rgb(0x232B3B).into(),
            on_surface: rgb(0xE6EDF3).into(),
            on_surface_variant: rgb(0x8B949E).into(),
            border: rgb(0x262E3D).into(),
            success: rgb(0x3FB950).into(),
            success_container: rgb(0x112B1B).into(),
            warning: rgb(0xD29922).into(),
            warning_container: rgb(0x2B210B).into(),
            error: rgb(0xF85149).into(),
            error_container: rgb(0x321417).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            primary: rgb(0x0058BE).into(),
            on_primary: rgb(0xFFFFFF).into(),
            primary_container: rgb(0xD8E2FF).into(),
            on_primary_container: rgb(0x001A42).into(),
            background: rgb(0xF8FAFC).into(),
            surface_low: rgb(0xFFFFFF).into(),
            surface: rgb(0xF1F5F9).into(),
            surface_high: rgb(0xE2E8F0).into(),
            on_surface: rgb(0x0F172A).into(),
            on_surface_variant: rgb(0x475569).into(),
            border: rgb(0xE2E8F0).into(),
            success: rgb(0x1A7F37).into(),
            success_container: rgb(0xDAFBE1).into(),
            warning: rgb(0x9A6700).into(),
            warning_container: rgb(0xFFF8C5).into(),
            error: rgb(0xCF222E).into(),
            error_container: rgb(0xFFEBE9).into(),
        }
    }

    pub fn node_accent(&self, kind: &ArchNodeKind) -> Hsla {
        match kind {
            ArchNodeKind::Client | ArchNodeKind::CDN => rgb(0x58A6FF).into(),
            ArchNodeKind::LoadBalancer => rgb(0xA371F7).into(),
            ArchNodeKind::Service => rgb(0x3FB950).into(),
            ArchNodeKind::SQLDatabase | ArchNodeKind::NoSQLDatabase => rgb(0xF78166).into(),
            ArchNodeKind::Cache => rgb(0xFF7B72).into(),
            ArchNodeKind::Queue => rgb(0xD29922).into(),
            ArchNodeKind::ObjectStorage | ArchNodeKind::TextNote => self.on_surface_variant,
        }
    }
}
