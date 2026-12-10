//! The private messages exchanged by the desktop host and its GPUI clipboard window.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CardSearch {
    pub query: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub limit: usize,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum CardRequest {
    Search(CardSearch),
    Add(String),
    Row {
        id: String,
        action: RowAction,
    },
    Selection {
        ids: Vec<String>,
        action: SelectionAction,
    },
    Tool(CardTool),
    Files(Vec<PathBuf>),
    Delete(Vec<String>),
    Undo,
    SendClipboard,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum RowAction {
    Activate,
    Copy,
    Publish,
    Pin,
    Open,
    Download,
    Preview,
    Edit,
    Note,
    Transform,
    Translate,
    Duplicate,
    Save,
    Resend,
    Detail,
    QrCode,
    MoveUp,
    MoveDown,
    MoveTop,
    MoveBottom,
    MoveTo,
    Delete,
    ShowInMain,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum SelectionAction {
    Copy,
    Export,
    Pin,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum CardTool {
    MainWindow,
    Settings,
    Share,
    LeaveRoom,
    Devices,
    Safety,
    SendFile,
    Screenshot,
    Record,
    ClearHistory,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CardAction {
    pub action: RowAction,
    pub label: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CardRow {
    pub id: String,
    pub title: String,
    pub metadata: String,
    pub image_path: Option<String>,
    pub primary: Vec<CardAction>,
    pub more: Vec<CardAction>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CardAppearance {
    pub dark: bool,
    pub window_size: [f32; 2],
    pub background_path: Option<String>,
    pub background_dim: f32,
    pub canvas: u32,
    pub glass: u32,
    pub glass_border: u32,
    pub row: u32,
    pub row_border: u32,
    pub row_selected: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub record_accent: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct CardState {
    pub focus: bool,
    pub rows: Vec<CardRow>,
    pub total: usize,
    pub can_undo: bool,
    pub online: bool,
    pub joined: bool,
    pub has_history: bool,
    pub recording: bool,
    pub recording_busy: bool,
    pub recording_label: Option<String>,
    pub appearance: Option<CardAppearance>,
    pub notice: Option<String>,
}
