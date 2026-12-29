use crate::model::{AppPreferences, EventLogEntry, LogLevel, ProjectDocument};
use anyhow::{Context, Result};
use chrono::Utc;
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};

pub fn default_db_path() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    let dir = base.join("wirecast-rs");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("wirecast.db")
}

pub struct AppDatabase {
    conn: Connection,
}

impl AppDatabase {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("Failed to open SQLite DB at {}", path.display()))?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS kv_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS recent_documents (
                path TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                opened_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS event_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                level TEXT NOT NULL,
                category TEXT NOT NULL,
                message TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    pub fn load_preferences(&self) -> AppPreferences {
        let res: rusqlite::Result<String> = self.conn.query_row(
            "SELECT value FROM kv_settings WHERE key = 'preferences'",
            [],
            |row| row.get(0),
        );
        match res {
            Ok(json) => serde_json::from_str(&json).unwrap_or_default(),
            Err(_) => AppPreferences::default(),
        }
    }

    pub fn save_preferences(&self, prefs: &AppPreferences) -> Result<()> {
        let json = serde_json::to_string(prefs)?;
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO kv_settings (key, value, updated_at) VALUES ('preferences', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![json, now],
        )?;
        Ok(())
    }

    pub fn record_recent_document(&self, path: &Path, name: &str) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO recent_documents (path, name, opened_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(path) DO UPDATE SET name = excluded.name, opened_at = excluded.opened_at",
            params![path.to_string_lossy().to_string(), name, now],
        )?;
        Ok(())
    }

    pub fn list_recent_documents(&self, limit: usize) -> Vec<(String, String)> {
        let mut stmt = match self.conn.prepare(
            "SELECT path, name FROM recent_documents ORDER BY opened_at DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map(params![limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok();
        match rows {
            Some(iter) => iter.filter_map(|r| r.ok()).collect(),
            None => Vec::new(),
        }
    }

    pub fn append_log(&self, entry: &EventLogEntry) -> Result<()> {
        let lvl = match entry.level {
            LogLevel::Info => "INFO",
            LogLevel::Warning => "WARN",
            LogLevel::Error => "ERROR",
        };
        self.conn.execute(
            "INSERT INTO event_logs (timestamp, level, category, message) VALUES (?1, ?2, ?3, ?4)",
            params![entry.timestamp.to_rfc3339(), lvl, entry.category, entry.message],
        )?;
        Ok(())
    }

    pub fn recent_logs(&self, limit: usize) -> Vec<EventLogEntry> {
        let mut stmt = match self.conn.prepare(
            "SELECT timestamp, level, category, message FROM event_logs ORDER BY id DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let ts: String = r.get(0)?;
                let lvl: String = r.get(1)?;
                let cat: String = r.get(2)?;
                let msg: String = r.get(3)?;
                let timestamp = chrono::DateTime::parse_from_rfc3339(&ts)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now());
                let level = match lvl.as_str() {
                    "WARN" => LogLevel::Warning,
                    "ERROR" => LogLevel::Error,
                    _ => LogLevel::Info,
                };
                Ok(EventLogEntry {
                    timestamp,
                    level,
                    category: cat,
                    message: msg,
                })
            })
            .ok();
        match rows {
            Some(iter) => iter.filter_map(|r| r.ok()).collect(),
            None => Vec::new(),
        }
    }
}

pub fn save_document(doc: &ProjectDocument, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(doc)?;
    std::fs::write(path, json)
        .with_context(|| format!("Failed to save Wirecast project to {}", path.display()))?;
    Ok(())
}

/// Platform-native path for periodic atomic project autosave & crash recovery
pub fn autosave_path() -> PathBuf {
    default_db_path()
        .parent()
        .unwrap_or_else(|| Path::new("/tmp"))
        .join("autosave_recovery.wcst")
}

/// Atomically write a crash-recovery autosave snapshot (temp file + rename so crashes never corrupt it)
pub fn write_autosave_snapshot(doc: &ProjectDocument) -> Result<PathBuf> {
    let target = autosave_path();
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = target.with_extension("wcst.tmp");
    let json = serde_json::to_string(doc)?;
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, &target)?;
    Ok(target)
}

pub fn check_autosave_recovery() -> Option<PathBuf> {
    let p = autosave_path();
    if p.exists() { Some(p) } else { None }
}

pub fn clear_autosave_recovery() {
    let _ = std::fs::remove_file(autosave_path());
}

pub fn load_document(path: &Path) -> Result<ProjectDocument> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read Wirecast project at {}", path.display()))?;
    let doc: ProjectDocument = serde_json::from_str(&raw)
        .with_context(|| format!("Failed to parse Wirecast project at {}", path.display()))?;
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::default_project_document;

    #[test]
    fn roundtrip_document_and_sqlite() {
        let db = AppDatabase::open_in_memory().unwrap();
        let mut prefs = db.load_preferences();
        prefs.video_display_rate = 60;
        db.save_preferences(&prefs).unwrap();
        let loaded = db.load_preferences();
        assert_eq!(loaded.video_display_rate, 60);

        let doc = default_project_document();
        let tmp = std::env::temp_dir().join("wirecast_rs_test_doc.wcst");
        save_document(&doc, &tmp).unwrap();
        let doc2 = load_document(&tmp).unwrap();
        assert_eq!(doc2.master_layers.len(), 5);
        assert_eq!(doc2.name, doc.name);
        let _ = std::fs::remove_file(&tmp);
    }
}
