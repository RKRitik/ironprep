use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DsaLanguage {
    JavaScript,
    Java,
}

impl DsaLanguage {
    pub fn label(self) -> &'static str {
        match self {
            DsaLanguage::JavaScript => "JavaScript",
            DsaLanguage::Java => "Java",
        }
    }

    pub fn filename(self) -> &'static str {
        match self {
            DsaLanguage::JavaScript => "Solution.js",
            DsaLanguage::Java => "Solution.java",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JsBackend {
    Boa,
    Node,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DsaCaseResult {
    pub name: String,
    pub passed: bool,
    pub input_json: String,
    pub expected_json: String,
    pub actual_json: Option<String>,
    pub stdout: String,
    pub error: Option<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DsaRunReport {
    pub language: DsaLanguage,
    pub backend_label: String,
    pub passed_count: usize,
    pub total_count: usize,
    pub all_passed: bool,
    pub total_elapsed_ms: u64,
    pub compile_error: Option<String>,
    pub cases: Vec<DsaCaseResult>,
}

impl DsaRunReport {
    pub fn compile_failure(
        language: DsaLanguage,
        backend_label: impl Into<String>,
        total_count: usize,
        error: impl Into<String>,
    ) -> Self {
        Self {
            language,
            backend_label: backend_label.into(),
            passed_count: 0,
            total_count,
            all_passed: false,
            total_elapsed_ms: 0,
            compile_error: Some(error.into()),
            cases: Vec::new(),
        }
    }
}
