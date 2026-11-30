use crate::models::Internship;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, serde::Serialize)]
pub struct RunSummary {
    pub id: i64,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub source: String,
    pub total_fetched: i64,
    pub total_matched: i64,
    pub error: Option<String>,
}

/// Each method opens its own short-lived connection; SQLite in WAL mode
/// handles the resulting concurrent access from the CLI and web binaries
/// without needing a connection pool for a tool this size.
pub struct Db {
    path: PathBuf,
}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let db = Db {
            path: path.as_ref().to_path_buf(),
        };
        db.connect()?.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS runs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 started_at TEXT NOT NULL,
                 finished_at TEXT,
                 source TEXT NOT NULL,
                 total_fetched INTEGER NOT NULL DEFAULT 0,
                 total_matched INTEGER NOT NULL DEFAULT 0,
                 error TEXT
             );
             CREATE TABLE IF NOT EXISTS listings (
                 id TEXT PRIMARY KEY,
                 data TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS run_matches (
                 run_id INTEGER NOT NULL REFERENCES runs(id),
                 listing_id TEXT NOT NULL REFERENCES listings(id),
                 PRIMARY KEY (run_id, listing_id)
             );",
        )?;
        Ok(db)
    }

    fn connect(&self) -> Result<Connection> {
        let conn = Connection::open(&self.path).context("opening sqlite database")?;
        conn.busy_timeout(Duration::from_secs(5))?;
        Ok(conn)
    }

    pub fn record_run_start(&self, source: &str) -> Result<i64> {
        let conn = self.connect()?;
        conn.execute(
            "INSERT INTO runs (started_at, source) VALUES (?1, ?2)",
            (Utc::now().to_rfc3339(), source),
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn record_run_finish(
        &self,
        run_id: i64,
        total_fetched: i64,
        total_matched: i64,
        error: Option<&str>,
    ) -> Result<()> {
        let conn = self.connect()?;
        conn.execute(
            "UPDATE runs SET finished_at = ?1, total_fetched = ?2, total_matched = ?3, error = ?4 WHERE id = ?5",
            (
                Utc::now().to_rfc3339(),
                total_fetched,
                total_matched,
                error,
                run_id,
            ),
        )?;
        Ok(())
    }

    /// Upserts every listing from a fetch, matched or not, so later local
    /// filtering (e.g. the web dashboard) can search the whole fetched
    /// universe rather than only what passed the criteria active at fetch
    /// time. Call this before `save_matches` for the same run, so that any
    /// enrichment applied to the matched subset overwrites these rows with
    /// the enriched data rather than the other way around.
    pub fn save_listings(&self, listings: &[&Internship]) -> Result<()> {
        let mut conn = self.connect()?;
        let tx = conn.transaction()?;
        for listing in listings {
            let data = serde_json::to_string(listing)?;
            tx.execute(
                "INSERT INTO listings (id, data) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET data = excluded.data",
                (&listing.id, &data),
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn save_matches(&self, run_id: i64, listings: &[&Internship]) -> Result<()> {
        let mut conn = self.connect()?;
        let tx = conn.transaction()?;
        for listing in listings {
            let data = serde_json::to_string(listing)?;
            tx.execute(
                "INSERT INTO listings (id, data) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET data = excluded.data",
                (&listing.id, &data),
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO run_matches (run_id, listing_id) VALUES (?1, ?2)",
                (run_id, &listing.id),
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_runs(&self, limit: i64) -> Result<Vec<RunSummary>> {
        let conn = self.connect()?;
        let mut stmt = conn.prepare(
            "SELECT id, started_at, finished_at, source, total_fetched, total_matched, error
             FROM runs ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |row| {
            Ok(RunSummary {
                id: row.get(0)?,
                started_at: parse_dt(row.get::<_, String>(1)?),
                finished_at: row
                    .get::<_, Option<String>>(2)?
                    .map(parse_dt),
                source: row.get(3)?,
                total_fetched: row.get(4)?,
                total_matched: row.get(5)?,
                error: row.get(6)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .context("reading runs")
    }

    pub fn matches_for_run(&self, run_id: i64) -> Result<Vec<Internship>> {
        let conn = self.connect()?;
        let mut stmt = conn.prepare(
            "SELECT l.data FROM listings l
             JOIN run_matches rm ON rm.listing_id = l.id
             WHERE rm.run_id = ?1",
        )?;
        let rows = stmt.query_map([run_id], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            let json = r?;
            out.push(serde_json::from_str(&json).context("deserializing stored listing")?);
        }
        Ok(out)
    }

    pub fn latest_matches(&self) -> Result<Vec<Internship>> {
        match self.list_runs(1)?.into_iter().next() {
            Some(run) => self.matches_for_run(run.id),
            None => Ok(Vec::new()),
        }
    }

    /// Every listing ever fetched (across all runs), regardless of whether it
    /// matched the criteria active at the time it was fetched.
    pub fn all_listings(&self) -> Result<Vec<Internship>> {
        let conn = self.connect()?;
        let mut stmt = conn.prepare("SELECT data FROM listings")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            let json = r?;
            out.push(serde_json::from_str(&json).context("deserializing stored listing")?);
        }
        Ok(out)
    }
}

fn parse_dt(s: String) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(&s)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}
