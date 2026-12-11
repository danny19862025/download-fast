use crate::category::Category;
use crate::model::{Download, Mirror, NewDownload, Segment, Status};
use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS downloads (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  url TEXT NOT NULL,
  file_name TEXT NOT NULL,
  dir TEXT NOT NULL,
  auto_dir INTEGER NOT NULL,
  total INTEGER,
  done INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL,
  error TEXT,
  sha256 TEXT,
  connections INTEGER NOT NULL,
  category TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  etag TEXT,
  resumable INTEGER NOT NULL DEFAULT 0,
  probed INTEGER NOT NULL DEFAULT 0,
  custom_name INTEGER NOT NULL DEFAULT 0,
  position INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS mirrors (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  download_id INTEGER NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
  url TEXT NOT NULL,
  failures INTEGER NOT NULL DEFAULT 0,
  bad INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS segments (
  download_id INTEGER NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
  idx INTEGER NOT NULL,
  start INTEGER NOT NULL,
  end_ INTEGER NOT NULL,
  pos INTEGER NOT NULL,
  PRIMARY KEY (download_id, idx)
);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
"#;

const COLS: &str = "id,url,file_name,dir,auto_dir,total,done,status,error,sha256,connections,category,created_at,etag,resumable,probed,custom_name";

fn row_to_download(r: &rusqlite::Row) -> rusqlite::Result<Download> {
    Ok(Download {
        id: r.get(0)?,
        url: r.get(1)?,
        file_name: r.get(2)?,
        dir: PathBuf::from(r.get::<_, String>(3)?),
        auto_dir: r.get(4)?,
        total: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
        done: r.get::<_, i64>(6)? as u64,
        status: Status::parse(&r.get::<_, String>(7)?),
        error: r.get(8)?,
        sha256: r.get(9)?,
        connections: r.get::<_, i64>(10)? as u8,
        category: Category::parse(&r.get::<_, String>(11)?),
        created_at: r.get(12)?,
        etag: r.get(13)?,
        resumable: r.get(14)?,
        probed: r.get(15)?,
        custom_name: r.get(16)?,
    })
}

fn to_i(v: u64) -> i64 {
    v.min(i64::MAX as u64) as i64
}

/// SQLite persistence. Cheap to clone; all access is serialised through one connection.
#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Store> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(c: Connection) -> Result<Store> {
        c.busy_timeout(Duration::from_secs(5))?;
        let _: String = c.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        c.pragma_update(None, "foreign_keys", true)?;
        c.execute_batch(SCHEMA)?;
        Ok(Store { conn: Arc::new(Mutex::new(c)) })
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn insert_download(&self, n: &NewDownload) -> Result<i64> {
        let first = n.urls.first().ok_or_else(|| anyhow!("no URL given"))?;
        let name = n
            .file_name
            .clone()
            .unwrap_or_else(|| crate::naming::filename_from(first, None));
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute(
            "INSERT INTO downloads (url,file_name,dir,auto_dir,status,sha256,connections,category,created_at,custom_name)
             VALUES (?1,?2,?3,?4,'queued',?5,?6,?7,?8,?9)",
            params![
                first,
                name,
                n.dir.as_ref().map(|d| d.to_string_lossy().to_string()).unwrap_or_default(),
                n.dir.is_none(),
                n.sha256.as_ref().map(|s| s.to_ascii_lowercase()),
                n.connections as i64,
                n.category.as_str(),
                chrono::Utc::now().timestamp(),
                n.file_name.is_some(),
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute("UPDATE downloads SET position = id WHERE id = ?1", [id])?;
        for u in &n.urls {
            tx.execute("INSERT INTO mirrors (download_id,url) VALUES (?1,?2)", params![id, u])?;
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn get(&self, id: i64) -> Result<Download> {
        self.c()
            .query_row(&format!("SELECT {COLS} FROM downloads WHERE id=?1"), [id], row_to_download)
            .optional()?
            .ok_or_else(|| anyhow!("no download with id {id}"))
    }

    pub fn list(&self) -> Result<Vec<Download>> {
        let c = self.c();
        let mut st = c.prepare(&format!("SELECT {COLS} FROM downloads ORDER BY position, id"))?;
        let rows = st.query_map([], row_to_download)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn set_status(&self, id: i64, status: Status, error: Option<&str>) -> Result<()> {
        self.c().execute(
            "UPDATE downloads SET status=?2, error=?3 WHERE id=?1",
            params![id, status.as_str(), error],
        )?;
        Ok(())
    }

    /// Crash recovery: anything left "running" goes back to the queue.
    pub fn requeue_running(&self) -> Result<()> {
        self.c().execute("UPDATE downloads SET status='queued' WHERE status='running'", [])?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_probe(
        &self,
        id: i64,
        file_name: &str,
        dir: &Path,
        total: Option<u64>,
        resumable: bool,
        etag: Option<&str>,
        category: Category,
    ) -> Result<()> {
        self.c().execute(
            "UPDATE downloads SET file_name=?2, dir=?3, total=?4, resumable=?5, etag=?6, category=?7, probed=1 WHERE id=?1",
            params![
                id,
                file_name,
                dir.to_string_lossy(),
                total.map(to_i),
                resumable,
                etag,
                category.as_str()
            ],
        )?;
        Ok(())
    }

    pub fn set_done_bytes(&self, id: i64, done: u64) -> Result<()> {
        self.c().execute("UPDATE downloads SET done=?2 WHERE id=?1", params![id, to_i(done)])?;
        Ok(())
    }

    pub fn set_finished(&self, id: i64, file_name: &str, total: u64) -> Result<()> {
        self.c().execute(
            "UPDATE downloads SET file_name=?2, total=?3, done=?3 WHERE id=?1",
            params![id, file_name, to_i(total)],
        )?;
        self.c().execute("DELETE FROM segments WHERE download_id=?1", [id])?;
        Ok(())
    }

    pub fn save_segments(&self, id: i64, segs: &[Segment]) -> Result<()> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM segments WHERE download_id=?1", [id])?;
        for (i, s) in segs.iter().enumerate() {
            tx.execute(
                "INSERT INTO segments (download_id,idx,start,end_,pos) VALUES (?1,?2,?3,?4,?5)",
                params![id, i as i64, to_i(s.start), to_i(s.end), to_i(s.pos)],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn segments(&self, id: i64) -> Result<Vec<Segment>> {
        let c = self.c();
        let mut st =
            c.prepare("SELECT start,end_,pos FROM segments WHERE download_id=?1 ORDER BY idx")?;
        let rows = st.query_map([id], |r| {
            Ok(Segment {
                start: r.get::<_, i64>(0)? as u64,
                end: r.get::<_, i64>(1)? as u64,
                pos: r.get::<_, i64>(2)? as u64,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn clear_segments(&self, id: i64) -> Result<()> {
        self.c().execute("DELETE FROM segments WHERE download_id=?1", [id])?;
        Ok(())
    }

    pub fn mirrors(&self, id: i64) -> Result<Vec<Mirror>> {
        let c = self.c();
        let mut st =
            c.prepare("SELECT id,url,failures,bad FROM mirrors WHERE download_id=?1 ORDER BY id")?;
        let rows = st.query_map([id], |r| {
            Ok(Mirror { id: r.get(0)?, url: r.get(1)?, failures: r.get(2)?, bad: r.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn set_mirror(&self, mirror_id: i64, failures: u32, bad: bool) -> Result<()> {
        self.c().execute(
            "UPDATE mirrors SET failures=?2, bad=?3 WHERE id=?1",
            params![mirror_id, failures, bad],
        )?;
        Ok(())
    }

    pub fn reset_mirrors(&self, id: i64) -> Result<()> {
        self.c().execute("UPDATE mirrors SET failures=0, bad=0 WHERE download_id=?1", [id])?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.c().execute("DELETE FROM downloads WHERE id=?1", [id])?;
        Ok(())
    }

    /// Move a download one place up (delta < 0) or down (delta > 0) in the queue.
    pub fn move_in_queue(&self, id: i64, delta: i32) -> Result<()> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let pos: i64 = tx.query_row("SELECT position FROM downloads WHERE id=?1", [id], |r| r.get(0))?;
        let neighbour: Option<(i64, i64)> = if delta < 0 {
            tx.query_row(
                "SELECT id, position FROM downloads WHERE position < ?1 ORDER BY position DESC LIMIT 1",
                [pos],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
        } else {
            tx.query_row(
                "SELECT id, position FROM downloads WHERE position > ?1 ORDER BY position ASC LIMIT 1",
                [pos],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
        };
        if let Some((nid, npos)) = neighbour {
            tx.execute("UPDATE downloads SET position=?2 WHERE id=?1", params![id, npos])?;
            tx.execute("UPDATE downloads SET position=?2 WHERE id=?1", params![nid, pos])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .c()
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.c().execute(
            "INSERT INTO settings (key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_download_with_segments_and_mirrors() {
        let s = Store::open_in_memory().unwrap();
        let id = s
            .insert_download(&NewDownload {
                urls: vec!["http://a/f.iso".into(), "http://b/f.iso".into()],
                file_name: None,
                dir: None,
                sha256: Some("AB".repeat(32)),
                connections: 8,
                category: Category::Other,
            })
            .unwrap();
        let d = s.get(id).unwrap();
        assert_eq!(d.file_name, "f.iso");
        assert!(d.auto_dir);
        assert_eq!(d.status, Status::Queued);
        assert_eq!(d.sha256.as_deref(), Some("ab".repeat(32).as_str()));
        assert_eq!(s.mirrors(id).unwrap().len(), 2);

        let segs = vec![Segment { start: 0, end: 9, pos: 5 }, Segment { start: 10, end: 19, pos: 10 }];
        s.save_segments(id, &segs).unwrap();
        assert_eq!(s.segments(id).unwrap(), segs);

        s.set_status(id, Status::Failed, Some("boom")).unwrap();
        let d = s.get(id).unwrap();
        assert_eq!(d.status, Status::Failed);
        assert_eq!(d.error.as_deref(), Some("boom"));

        s.delete(id).unwrap();
        assert!(s.get(id).is_err());
        assert!(s.segments(id).unwrap().is_empty());
        assert!(s.mirrors(id).unwrap().is_empty());
    }

    #[test]
    fn queue_reorder() {
        let s = Store::open_in_memory().unwrap();
        let mk = |u: &str| NewDownload {
            urls: vec![u.into()],
            file_name: None,
            dir: None,
            sha256: None,
            connections: 8,
            category: Category::Other,
        };
        let a = s.insert_download(&mk("http://x/a")).unwrap();
        let b = s.insert_download(&mk("http://x/b")).unwrap();
        s.move_in_queue(b, -1).unwrap();
        let ids: Vec<i64> = s.list().unwrap().iter().map(|d| d.id).collect();
        assert_eq!(ids, vec![b, a]);
    }
}
