use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Dsa,
    Sql,
    SystemDesign,
}

impl Category {
    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Dsa => "dsa",
            Category::Sql => "sql",
            Category::SystemDesign => "system-design",
        }
    }
}

impl FromStr for Category {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "dsa" => Ok(Category::Dsa),
            "sql" => Ok(Category::Sql),
            "system-design" => Ok(Category::SystemDesign),
            other => Err(format!("unknown category '{other}'")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DsaConfig {
    pub entry_function: String,
    pub java_method_signature: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

fn default_timeout_ms() -> u64 {
    2000
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqlConfig {
    #[serde(default = "default_true")]
    pub check_column_names: bool,
    #[serde(default)]
    pub check_row_order: bool,
    #[serde(default)]
    pub allow_ddl: bool,
    pub target_query_marker: Option<String>,
    #[serde(default)]
    pub require_plan_substrings: Vec<String>,
    #[serde(default)]
    pub forbid_plan_substrings: Vec<String>,
    pub max_execution_ms: Option<u64>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McqItem {
    pub id: String,
    pub question: String,
    pub options: Vec<String>,
    pub answer_index: usize,
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProblemMeta {
    pub id: String,
    pub title: String,
    pub category: Category,
    pub difficulty: Difficulty,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub links: Vec<Link>,
    pub dsa_config: Option<DsaConfig>,
    pub sql_config: Option<SqlConfig>,
    #[serde(default)]
    pub mcqs: Vec<McqItem>,
    #[serde(default)]
    pub hints: Vec<String>,
    #[serde(default)]
    pub pseudocode: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DsaTestCase {
    pub name: String,
    pub args: Vec<serde_json::Value>,
    pub expected: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchNodeKind {
    Client,
    CDN,
    LoadBalancer,
    Service,
    SQLDatabase,
    NoSQLDatabase,
    Cache,
    Queue,
    ObjectStorage,
    TextNote,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchNode {
    pub id: String,
    pub kind: ArchNodeKind,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchEdge {
    pub id: String,
    pub from_node: String,
    pub to_node: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "default_edge_style")]
    pub style: String,
}

fn default_edge_style() -> String {
    "solid".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasDocument {
    pub version: u32,
    pub viewport: Viewport,
    pub nodes: Vec<ArchNode>,
    pub edges: Vec<ArchEdge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ProblemContent {
    Dsa {
        starter_js: String,
        starter_java: String,
        tests: Vec<DsaTestCase>,
    },
    Sql {
        setup_sql: String,
        solution_sql: String,
    },
    SystemDesign {
        starter_canvas: CanvasDocument,
        reference_canvas: CanvasDocument,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProblemBundle {
    pub slug: String,
    pub dir: PathBuf,
    pub meta: ProblemMeta,
    pub prompt_md: String,
    pub pseudocode: Option<String>,
    pub content: ProblemContent,
}
