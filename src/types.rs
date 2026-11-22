use serde::Deserialize;

pub const SEPARATOR: &str = "󰇝";

#[derive(Debug)]
pub enum FetchError {
    IpcUnavailable,
    Other(()),
}

#[derive(Debug, Deserialize)]
pub struct Switchable {
    pub window_id: u64,
    pub title: String,
    pub app_id: String,
    pub workspace_id: u64,
    pub is_urgent: bool,
}
