//! Local session persistence. Only caption text and timestamps are stored;
//! audio is never written to disk.

use std::path::Path;

use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::captions::{CaptionWord, assemble};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("session storage: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("session storage: {0}")]
    Io(#[from] std::io::Error),
    #[error("session storage: {0}")]
    Json(#[from] serde_json::Error),
    #[error("session not found: {0}")]
    NotFound(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewSession {
    pub title: String,
    pub source: String,
    pub language: String,
    pub model_pack: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_ms: i64,
    pub source: String,
    pub language: String,
    pub model_pack: String,
    pub status: String,
    pub preview: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionDetail {
    pub session: SessionSummary,
    pub words: Vec<CaptionWord>,
}

const SCHEMA: &str = r#"
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL,
    language TEXT NOT NULL,
    model_pack TEXT NOT NULL,
    status TEXT NOT NULL,
    preview TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS segments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    words_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_segments_session ON segments(session_id, seq);
CREATE INDEX IF NOT EXISTS idx_sessions_started ON sessions(started_at DESC);
PRAGMA user_version = 1;
"#;

pub struct Store {
    connection: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        Self::from_connection(connection)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        let connection = Connection::open_in_memory()?;
        Self::from_connection(connection)
    }

    fn from_connection(connection: Connection) -> Result<Self, StoreError> {
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        connection.execute_batch(SCHEMA)?;
        let store = Self { connection };
        store.recover_interrupted()?;
        store.prune_empty_sessions()?;
        Ok(store)
    }

    /// Mark sessions that were active when the previous process ended. Their
    /// committed segments are preserved and can still be exported.
    fn recover_interrupted(&self) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE sessions SET status = 'interrupted', ended_at = COALESCE(ended_at, ?1)
             WHERE status = 'active'",
            params![now_rfc3339()],
        )?;
        Ok(())
    }

    /// Empty sessions are never useful, including ones that were interrupted
    /// before any speech was committed. Remove them during startup recovery so
    /// history stays focused on real captions.
    fn prune_empty_sessions(&self) -> Result<(), StoreError> {
        self.connection.execute(
            "DELETE FROM sessions
             WHERE NOT EXISTS (
                 SELECT 1 FROM segments WHERE segments.session_id = sessions.id
             )",
            [],
        )?;
        Ok(())
    }

    pub fn start_session(&mut self, session: &NewSession) -> Result<SessionSummary, StoreError> {
        let id = Uuid::new_v4().to_string();
        let started_at = now_rfc3339();
        let title = if session.title.trim().is_empty() {
            "Captions".to_string()
        } else {
            session.title.trim().to_string()
        };
        self.connection.execute(
            "INSERT INTO sessions (id, title, started_at, source, language, model_pack, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'active')",
            params![
                id,
                title,
                started_at,
                session.source,
                session.language,
                session.model_pack
            ],
        )?;
        Ok(SessionSummary {
            id,
            title,
            started_at,
            ended_at: None,
            duration_ms: 0,
            source: session.source.clone(),
            language: session.language.clone(),
            model_pack: session.model_pack.clone(),
            status: "active".into(),
            preview: String::new(),
        })
    }

    /// Append finalized words to the current session. The text is stored as a
    /// segment and used to update the searchable list preview.
    pub fn append_words(
        &mut self,
        session_id: &str,
        words: &[CaptionWord],
    ) -> Result<(), StoreError> {
        if words.is_empty() {
            return Ok(());
        }
        let transaction = self.connection.transaction()?;
        let next_seq: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM segments WHERE session_id = ?1",
            params![session_id],
            |row| row.get(0),
        )?;
        let json = serde_json::to_string(words)?;
        transaction.execute(
            "INSERT INTO segments (session_id, seq, words_json) VALUES (?1, ?2, ?3)",
            params![session_id, next_seq, json],
        )?;
        let segment_text = assemble(words);
        transaction.execute(
            "UPDATE sessions SET preview = substr(CASE WHEN preview = '' THEN ?1 ELSE preview || ' ' || ?1 END, 1, 240)
             WHERE id = ?2",
            params![segment_text, session_id],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn finish_session(
        &mut self,
        session_id: &str,
        duration_ms: i64,
        interrupted: bool,
    ) -> Result<(), StoreError> {
        let status = if interrupted {
            "interrupted"
        } else {
            "completed"
        };
        let changed = self.connection.execute(
            "UPDATE sessions SET ended_at = ?1, duration_ms = ?2, status = ?3 WHERE id = ?4",
            params![now_rfc3339(), duration_ms.max(0), status, session_id],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(session_id.to_string()));
        }
        Ok(())
    }

    /// Replace all stored words for a session (used when the recognizer emits
    /// a final `Replace` event, e.g. paragraph-formatted output).
    pub fn replace_words(
        &mut self,
        session_id: &str,
        words: &[CaptionWord],
    ) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "DELETE FROM segments WHERE session_id = ?1",
            params![session_id],
        )?;
        let preview = assemble(words);
        if !words.is_empty() {
            let json = serde_json::to_string(words)?;
            transaction.execute(
                "INSERT INTO segments (session_id, seq, words_json) VALUES (?1, 1, ?2)",
                params![session_id, json],
            )?;
        }
        transaction.execute(
            "UPDATE sessions SET preview = substr(?1, 1, 240) WHERE id = ?2",
            params![preview, session_id],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn rename_session(&mut self, session_id: &str, title: &str) -> Result<(), StoreError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(StoreError::NotFound("empty title".into()));
        }
        self.connection.execute(
            "UPDATE sessions SET title = ?1 WHERE id = ?2",
            params![title, session_id],
        )?;
        Ok(())
    }

    pub fn delete_session(&mut self, session_id: &str) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM sessions WHERE id = ?1", params![session_id])?;
        Ok(())
    }

    pub fn clear_history(&mut self) -> Result<(), StoreError> {
        self.connection
            .execute_batch("DELETE FROM segments; DELETE FROM sessions;")?;
        Ok(())
    }

    pub fn list_sessions(&self, search: Option<&str>) -> Result<Vec<SessionSummary>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT id, title, started_at, ended_at, duration_ms, source, language,
                    model_pack, status, preview
             FROM sessions
             WHERE (?1 IS NULL OR title LIKE ?2 ESCAPE '\\' OR preview LIKE ?2 ESCAPE '\\')
             ORDER BY started_at DESC
             LIMIT 500",
        )?;
        let pattern = search
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| format!("%{}%", escape_like(value)));
        let rows = statement.query_map(params![search, pattern], row_to_summary)?;
        let mut sessions = Vec::new();
        for row in rows {
            sessions.push(row?);
        }
        Ok(sessions)
    }

    pub fn get_session(&self, session_id: &str) -> Result<SessionDetail, StoreError> {
        let session = self
            .connection
            .query_row(
                "SELECT id, title, started_at, ended_at, duration_ms, source, language,
                        model_pack, status, preview
                 FROM sessions WHERE id = ?1",
                params![session_id],
                row_to_summary,
            )
            .optional()?
            .ok_or_else(|| StoreError::NotFound(session_id.to_string()))?;

        let mut statement = self
            .connection
            .prepare("SELECT words_json FROM segments WHERE session_id = ?1 ORDER BY seq ASC")?;
        let rows = statement.query_map(params![session_id], |row| row.get::<_, String>(0))?;
        let mut words = Vec::new();
        for row in rows {
            let json = row?;
            let mut segment: Vec<CaptionWord> = serde_json::from_str(&json)?;
            words.append(&mut segment);
        }
        Ok(SessionDetail { session, words })
    }

    pub fn word_count(&self, session_id: &str) -> Result<usize, StoreError> {
        let count: i64 = self.connection.query_row(
            "SELECT COALESCE(SUM(json_array_length(words_json)), 0) FROM segments WHERE session_id = ?1",
            params![session_id],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    pub fn session_count(&self) -> Result<usize, StoreError> {
        let count: i64 = self
            .connection
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?;
        Ok(count as usize)
    }
}

fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn escape_like(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        if matches!(character, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

fn row_to_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionSummary> {
    Ok(SessionSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        started_at: row.get(2)?,
        ended_at: row.get(3)?,
        duration_ms: row.get(4)?,
        source: row.get(5)?,
        language: row.get(6)?,
        model_pack: row.get(7)?,
        status: row.get(8)?,
        preview: row.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Vec<CaptionWord> {
        vec![
            CaptionWord {
                text: "Hello".into(),
                start: 0.0,
                end: 0.4,
                join: false,
            },
            CaptionWord {
                text: "world".into(),
                start: 0.4,
                end: 0.8,
                join: false,
            },
        ]
    }

    #[test]
    fn round_trips_sessions_and_words() {
        let mut store = Store::open_in_memory().unwrap();
        let session = store
            .start_session(&NewSession {
                title: "Test session".into(),
                source: "microphone".into(),
                language: "en".into(),
                model_pack: "en-es-it-pt".into(),
            })
            .unwrap();
        store.append_words(&session.id, &words()).unwrap();
        store.finish_session(&session.id, 1200, false).unwrap();

        let listed = store.list_sessions(None).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].preview, "Hello world");
        assert_eq!(listed[0].status, "completed");

        let detail = store.get_session(&session.id).unwrap();
        assert_eq!(detail.words, words());
        assert_eq!(store.word_count(&session.id).unwrap(), 2);
        store.rename_session(&session.id, "Renamed").unwrap();
        assert_eq!(
            store.get_session(&session.id).unwrap().session.title,
            "Renamed"
        );
        store.delete_session(&session.id).unwrap();
        assert_eq!(store.session_count().unwrap(), 0);
    }

    #[test]
    fn recovers_interrupted_active_sessions() {
        let mut store = Store::open_in_memory().unwrap();
        let session = store
            .start_session(&NewSession {
                title: "Live".into(),
                source: "system".into(),
                language: "en".into(),
                model_pack: "en-es-it-pt".into(),
            })
            .unwrap();
        store.append_words(&session.id, &words()).unwrap();
        // Reopen the same connection path: use a file-backed store.
        drop(store);

        let temp = tempfile::NamedTempFile::new().unwrap();
        let path = temp.path().to_path_buf();
        let mut file_store = Store::open(&path).unwrap();
        let session = file_store
            .start_session(&NewSession {
                title: "Crash test".into(),
                source: "system".into(),
                language: "en".into(),
                model_pack: "en-es-it-pt".into(),
            })
            .unwrap();
        file_store.append_words(&session.id, &words()).unwrap();
        drop(file_store);

        let reopened = Store::open(&path).unwrap();
        let detail = reopened.get_session(&session.id).unwrap();
        assert_eq!(detail.session.status, "interrupted");
        assert_eq!(detail.words, words());
    }

    #[test]
    fn drops_empty_sessions_on_startup() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("captionr.sqlite3");
        let mut store = Store::open(&path).unwrap();
        store
            .start_session(&NewSession {
                title: "No speech".into(),
                source: "system".into(),
                language: "en".into(),
                model_pack: "en-es-it-pt".into(),
            })
            .unwrap();
        drop(store);

        let reopened = Store::open(&path).unwrap();
        assert_eq!(reopened.session_count().unwrap(), 0);
    }

    #[test]
    fn search_matches_title_and_preview() {
        let mut store = Store::open_in_memory().unwrap();
        let session = store
            .start_session(&NewSession {
                title: "Planning meeting".into(),
                source: "system".into(),
                language: "en".into(),
                model_pack: "en-es-it-pt".into(),
            })
            .unwrap();
        store.append_words(&session.id, &words()).unwrap();
        assert_eq!(store.list_sessions(Some("planning")).unwrap().len(), 1);
        assert_eq!(store.list_sessions(Some("world")).unwrap().len(), 1);
        assert!(store.list_sessions(Some("nothing")).unwrap().is_empty());
        assert!(
            Store::open_in_memory()
                .unwrap()
                .get_session("missing")
                .is_err()
        );
    }
}
