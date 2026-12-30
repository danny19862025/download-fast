use crate::store::Store;
use anyhow::Result;
use chrono::NaiveTime;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Time window in which queued downloads may run. May cross midnight (e.g. 23:00-07:00).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    pub start: NaiveTime,
    pub stop: NaiveTime,
}

impl Schedule {
    pub fn contains(&self, t: NaiveTime) -> bool {
        if self.start <= self.stop {
            t >= self.start && t < self.stop
        } else {
            t >= self.start || t < self.stop
        }
    }

    /// Parse `HH:MM-HH:MM`.
    pub fn parse(s: &str) -> Option<Schedule> {
        let (a, b) = s.split_once('-')?;
        let start = NaiveTime::parse_from_str(a.trim(), "%H:%M").ok()?;
        let stop = NaiveTime::parse_from_str(b.trim(), "%H:%M").ok()?;
        Some(Schedule { start, stop })
    }

    pub fn label(&self) -> String {
        format!("{}-{}", self.start.format("%H:%M"), self.stop.format("%H:%M"))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Downloads running at the same time.
    pub max_parallel: usize,
    /// Connections per download for new downloads (1..=32).
    pub connections: u8,
    /// Global speed limit in bytes per second; None = unlimited.
    pub speed_limit: Option<u64>,
    /// Base download folder.
    pub base_dir: PathBuf,
    /// Put files into Video/Music/... sub-folders.
    pub sort_by_category: bool,
    pub schedule: Option<Schedule>,
    pub dark_mode: bool,
    /// "Match Windows": follow the system's light/dark setting instead of `dark_mode`.
    pub follow_system_theme: bool,
    /// Use the person's own colours below (0xRRGGBB) instead of dark or light.
    pub custom_theme: bool,
    pub custom_background: u32,
    pub custom_panel: u32,
    pub custom_accent: u32,
    /// Window colours: background, bottom dock and window frame (preset names).
    pub background: String,
    pub dock_color: String,
    pub frame_color: String,
    /// Offer to download file links copied to the clipboard.
    pub watch_clipboard: bool,
    /// Opening at sign-in has been turned on once, as the default for installed copies.
    /// After that the person's own choice stands, through updates too.
    pub autostart_defaulted: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_parallel: 3,
            connections: crate::DEFAULT_CONNECTIONS,
            speed_limit: None,
            base_dir: crate::paths::default_download_dir(),
            sort_by_category: false,
            schedule: None,
            dark_mode: true,
            follow_system_theme: false,
            custom_theme: false,
            custom_background: 0xf3efe6,
            custom_panel: 0xfffdf8,
            custom_accent: 0xb4532a,
            background: "black".into(),
            dock_color: "glass".into(),
            frame_color: "match".into(),
            watch_clipboard: true,
            autostart_defaulted: false,
        }
    }
}

impl Config {
    pub fn normalized(mut self) -> Self {
        self.connections = self.connections.clamp(1, crate::MAX_CONNECTIONS);
        self.max_parallel = self.max_parallel.clamp(1, 20);
        if self.speed_limit == Some(0) {
            self.speed_limit = None;
        }
        self
    }

    /// The theme by name: "dark", "light", "system" or "custom".
    pub fn theme(&self) -> &'static str {
        if self.custom_theme {
            return "custom";
        }
        match (self.follow_system_theme, self.dark_mode) {
            (true, _) => "system",
            (false, true) => "dark",
            (false, false) => "light",
        }
    }

    /// Set the theme by name; false for a name that isn't one of the four.
    pub fn set_theme(&mut self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "custom" => {}
            "system" => self.follow_system_theme = true,
            "dark" => (self.follow_system_theme, self.dark_mode) = (false, true),
            "light" => (self.follow_system_theme, self.dark_mode) = (false, false),
            _ => return false,
        }
        self.custom_theme = name == "custom";
        true
    }

    pub fn load(store: &Store) -> Result<Config> {
        Ok(match store.get_setting("config")? {
            Some(s) => serde_json::from_str::<Config>(&s).unwrap_or_default().normalized(),
            None => Config::default(),
        })
    }

    pub fn save(&self, store: &Store) -> Result<()> {
        store.set_setting("config", &serde_json::to_string(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults() {
        let c = Config::default();
        assert_eq!(c.connections, 8);
        assert_eq!(c.max_parallel, 3);
        assert!(!c.sort_by_category);
        let n = Config { connections: 99, speed_limit: Some(0), ..c.clone() }.normalized();
        assert_eq!(n.connections, 32);
        assert_eq!(n.speed_limit, None);

        let s = Store::open_in_memory().unwrap();
        assert_eq!(Config::load(&s).unwrap(), c);
        let mut c2 = c.clone();
        c2.max_parallel = 5;
        c2.schedule = Schedule::parse("23:00-07:00");
        c2.save(&s).unwrap();
        assert_eq!(Config::load(&s).unwrap(), c2);
    }

    #[test]
    fn theme_names() {
        let mut c = Config::default();
        assert_eq!(c.theme(), "dark");
        assert!(c.set_theme("Light"));
        assert_eq!((c.theme(), c.dark_mode), ("light", false));
        // Following the system keeps the last chosen colour as the fallback.
        assert!(c.set_theme("system"));
        assert_eq!((c.theme(), c.dark_mode), ("system", false));
        assert!(!c.set_theme("purple"));
        assert_eq!(c.theme(), "system");
        assert!(c.set_theme("custom"));
        assert_eq!(c.theme(), "custom");
        assert!(c.set_theme("dark"));
        assert_eq!(c.theme(), "dark");
        // Settings saved before this option existed still load.
        let old: Config = serde_json::from_str(r#"{"dark_mode":false}"#).unwrap();
        assert_eq!(old.theme(), "light");
    }

    #[test]
    fn schedule_overnight() {
        let s = Schedule::parse("23:00-07:00").unwrap();
        let t = |h, m| NaiveTime::from_hms_opt(h, m, 0).unwrap();
        assert!(s.contains(t(23, 30)));
        assert!(s.contains(t(3, 0)));
        assert!(!s.contains(t(12, 0)));
        let d = Schedule::parse("09:00-17:00").unwrap();
        assert!(d.contains(t(9, 0)));
        assert!(!d.contains(t(17, 0)));
        assert!(Schedule::parse("bad").is_none());
    }
}
