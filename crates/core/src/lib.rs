//! Download Fast core: download engine, persistence, queue and local control channel.

pub mod category;
pub mod config;
pub mod engine;
pub mod ipc;
pub mod limiter;
pub mod manager;
pub mod model;
pub mod naming;
pub mod paths;
pub mod probe;
pub mod segment;
pub mod store;
pub mod util;

pub use category::Category;
pub use config::{Config, Schedule};
pub use engine::{Progress, Tuning};
pub use manager::{AddRequest, DownloadInfo, Event, Manager};
pub use model::{Download, Mirror, Segment, Status};
pub use store::Store;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAX_CONNECTIONS: u8 = 32;
pub const DEFAULT_CONNECTIONS: u8 = 8;
