use crate::error::MemoryError;
use crate::models::{LearnerProfile, MistakeRecord, ReviewCard, StoredMessage};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub struct MemoryStore {
    conn: Connection,
}

impl MemoryStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, MemoryError> {
        let conn = Connection::open(path)?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self, MemoryError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> Result<(), MemoryError> {
        self.conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;

             CREATE TABLE IF NOT EXISTS learner_profile (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 target_language TEXT NOT NULL,
                 accent TEXT NOT NULL,
                 cefr_level TEXT NOT NULL,
                 updated_at TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS sessions (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 started_at TEXT NOT NULL,
                 ended_at TEXT,
                 summary TEXT
             );

             CREATE TABLE IF NOT EXISTS session_messages (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 session_id INTEGER NOT NULL,
                 role TEXT NOT NULL,
                 content TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 FOREIGN KEY(session_id) REFERENCES sessions(id) ON DELETE CASCADE
             );

             CREATE TABLE IF NOT EXISTS mistakes (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 session_id INTEGER NOT NULL,
                 spoken_text TEXT NOT NULL,
                 corrected_text TEXT NOT NULL,
                 category TEXT NOT NULL,
                 explanation TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 FOREIGN KEY(session_id) REFERENCES sessions(id) ON DELETE CASCADE
             );

             CREATE TABLE IF NOT EXISTS fsrs_cards (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 concept TEXT NOT NULL UNIQUE,
                 prompt TEXT NOT NULL,
                 stability REAL NOT NULL,
                 difficulty REAL NOT NULL,
                 reps INTEGER NOT NULL,
                 lapses INTEGER NOT NULL,
                 due_at TEXT NOT NULL
             );",
        )?;
        Ok(())
    }

    pub fn upsert_profile(
        &self,
        target_language: &str,
        accent: &str,
        cefr_level: &str,
    ) -> Result<(), MemoryError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO learner_profile (id, target_language, accent, cefr_level, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                 target_language = excluded.target_language,
                 accent = excluded.accent,
                 cefr_level = excluded.cefr_level,
                 updated_at = excluded.updated_at",
            params![target_language, accent, cefr_level, now],
        )?;
        Ok(())
    }

    pub fn get_profile(&self) -> Result<Option<LearnerProfile>, MemoryError> {
        self.conn
            .query_row(
                "SELECT id, target_language, accent, cefr_level, updated_at FROM learner_profile WHERE id = 1",
                [],
                |row| {
                    Ok(LearnerProfile {
                        id: row.get(0)?,
                        target_language: row.get(1)?,
                        accent: row.get(2)?,
                        cefr_level: row.get(3)?,
                        updated_at: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(MemoryError::from)
    }

    pub fn create_session(&self) -> Result<i64, MemoryError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO sessions (started_at) VALUES (?1)",
            params![now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn append_message(
        &self,
        session_id: i64,
        role: &str,
        content: &str,
    ) -> Result<(), MemoryError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO session_messages (session_id, role, content, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![session_id, role, content, now],
        )?;
        Ok(())
    }

    pub fn recent_messages(&self, limit: usize) -> Result<Vec<StoredMessage>, MemoryError> {
        let mut stmt = self.conn.prepare(
            "SELECT role, content, created_at FROM session_messages ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(StoredMessage {
                role: row.get(0)?,
                content: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?;

        let mut messages = Vec::new();
        for item in rows {
            messages.push(item?);
        }
        messages.reverse();
        Ok(messages)
    }

    pub fn record_mistake(&self, mistake: &MistakeRecord) -> Result<(), MemoryError> {
        self.conn.execute(
            "INSERT INTO mistakes (session_id, spoken_text, corrected_text, category, explanation, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                mistake.session_id,
                mistake.spoken_text,
                mistake.corrected_text,
                mistake.category,
                mistake.explanation,
                mistake.created_at
            ],
        )?;
        Ok(())
    }

    pub fn upsert_card(&self, card: &ReviewCard) -> Result<(), MemoryError> {
        self.conn.execute(
            "INSERT INTO fsrs_cards (concept, prompt, stability, difficulty, reps, lapses, due_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(concept) DO UPDATE SET
                 prompt = excluded.prompt,
                 stability = excluded.stability,
                 difficulty = excluded.difficulty,
                 reps = excluded.reps,
                 lapses = excluded.lapses,
                 due_at = excluded.due_at",
            params![
                card.concept,
                card.prompt,
                card.stability,
                card.difficulty,
                card.reps,
                card.lapses,
                card.due_at
            ],
        )?;
        Ok(())
    }

    pub fn due_cards(&self, now_iso: &str, limit: usize) -> Result<Vec<ReviewCard>, MemoryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, concept, prompt, stability, difficulty, reps, lapses, due_at
             FROM fsrs_cards
             WHERE due_at <= ?1
             ORDER BY due_at ASC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![now_iso, limit as i64], |row| {
            Ok(ReviewCard {
                id: row.get(0)?,
                concept: row.get(1)?,
                prompt: row.get(2)?,
                stability: row.get(3)?,
                difficulty: row.get(4)?,
                reps: row.get(5)?,
                lapses: row.get(6)?,
                due_at: row.get(7)?,
            })
        })?;

        let mut cards = Vec::new();
        for item in rows {
            cards.push(item?);
        }
        Ok(cards)
    }
}
