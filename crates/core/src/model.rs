use crate::category::Category;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Running,
    Paused,
    Done,
    Failed,
}

impl Status {
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Queued => "queued",
            Status::Running => "running",
            Status::Paused => "paused",
            Status::Done => "done",
            Status::Failed => "failed",
        }
    }

    pub fn parse(s: &str) -> Status {
        match s {
            "running" => Status::Running,
            "paused" => Status::Paused,
            "done" => Status::Done,
            "failed" => Status::Failed,
            _ => Status::Queued,
        }
    }

    pub fn is_settled(&self) -> bool {
        matches!(self, Status::Done | Status::Failed | Status::Paused)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Download {
    pub id: i64,
    pub url: String,
    pub file_name: String,
    pub dir: PathBuf,
    pub auto_dir: bool,
    pub total: Option<u64>,
    pub done: u64,
    pub status: Status,
    pub error: Option<String>,
    pub sha256: Option<String>,
    pub connections: u8,
    pub category: Category,
    pub created_at: i64,
    pub etag: Option<String>,
    pub resumable: bool,
    pub probed: bool,
    /// The user chose the file name; do not replace it with the server's.
    pub custom_name: bool,
}

impl Download {
    pub fn final_path(&self) -> PathBuf {
        self.dir.join(&self.file_name)
    }

    pub fn part_path(&self) -> PathBuf {
        self.dir.join(format!("{}.part", self.file_name))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mirror {
    pub id: i64,
    pub url: String,
    pub failures: u32,
    pub bad: bool,
}

/// A byte range of the file. `end` is inclusive; `pos` is the next byte to write.
/// `end == u64::MAX` means "until the server closes the connection" (unknown length).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    pub pos: u64,
}

impl Segment {
    pub fn new(start: u64, end: u64) -> Self {
        Segment { start, end, pos: start }
    }

    pub fn remaining(&self) -> u64 {
        if self.pos > self.end {
            0
        } else {
            (self.end - self.pos).saturating_add(1)
        }
    }

    pub fn is_done(&self) -> bool {
        self.pos > self.end
    }
}

#[derive(Clone, Debug)]
pub struct NewDownload {
    pub urls: Vec<String>,
    pub file_name: Option<String>,
    pub dir: Option<PathBuf>,
    pub sha256: Option<String>,
    pub connections: u8,
    pub category: Category,
}
