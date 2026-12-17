use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ThoughtStatus {
    Idea,
    InProgress,
    OnHold,
    Done,
}

impl ThoughtStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idea => "Idea",
            Self::InProgress => "In progress",
            Self::OnHold => "On hold",
            Self::Done => "Done",
        }
    }
}
impl rusqlite::types::FromSql for ThoughtStatus {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        match value.as_str()? {
            "IDEA" => Ok(Self::Idea),
            "IN_PROGRESS" => Ok(Self::InProgress),
            "ON_HOLD" => Ok(Self::OnHold),
            "DONE" => Ok(Self::Done),
            _ => Err(rusqlite::types::FromSqlError::InvalidType),
        }
    }
}
impl rusqlite::ToSql for ThoughtStatus {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(match self {
            Self::Idea => "IDEA",
            Self::InProgress => "IN_PROGRESS",
            Self::OnHold => "ON_HOLD",
            Self::Done => "DONE",
        }
        .into())
    }
}

#[derive(Debug, Serialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceState {
    pub workspaces: Vec<Workspace>,
    pub active_id: String,
    pub thoughts: i64,
    pub documents: i64,
    pub dependencies: i64,
    pub editor: Option<EditorSession>,
}

#[derive(Debug, Serialize)]
pub struct ThoughtSummary {
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: ThoughtStatus,
    pub flags: Vec<String>,
    pub opened: i64,
    pub excerpt: String,
    pub document: String,
}

#[derive(Debug, Serialize)]
pub struct ThoughtList {
    pub items: Vec<ThoughtSummary>,
    pub flags: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ThoughtUpdate {
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: ThoughtStatus,
    pub flags: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSession {
    pub thought_id: String,
    pub title: String,
    pub panels: Vec<EditorNote>,
    pub split_x: f64,
    pub split_y: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorNote {
    pub thought_id: String,
    pub owner_id: String,
    pub title: String,
    pub mode: String,
    pub preview_top: f64,
    pub preview_left: f64,
    pub document_id: String,
    pub document_title: String,
    pub markdown: String,
    pub revision: i64,
    pub cursor: i64,
    pub anchor: i64,
    pub scroll_top: f64,
    pub scroll_left: f64,
    pub scroll_from: i64,
    pub scroll_offset: f64,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSave {
    pub thought_id: String,
    pub mode: String,
    pub preview_top: f64,
    pub preview_left: f64,
    pub document_id: String,
    pub revision: i64,
    pub markdown: Option<String>,
    pub cursor: i64,
    pub anchor: i64,
    pub scroll_top: f64,
    pub scroll_left: f64,
    pub scroll_from: i64,
    pub scroll_offset: f64,
}

#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip)]
    pub retry_ms: Option<i64>,
}

impl AppError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retry_ms: None,
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        Self::new("database", format!("Local database error. {err}"))
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
