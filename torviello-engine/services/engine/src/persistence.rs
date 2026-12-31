// Copyright (c) 2026 Torviello.
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};
use tokio::sync::OnceCell;

use crate::error::{AppError, AppResult};

pub const MAX_POOL_CONNECTIONS: u32 = 8;
pub const MIGRATION_TIMEOUT_SECS: u64 = 60;
pub const BUSY_TIMEOUT_SECS: u64 = 5;
pub const HEALTH_TIMEOUT_SECS: u64 = 1;
pub const PURGE_INTERVAL_SECS: u64 = 3_600;

/// Durable view of an acquisition job. Holds no URL, path, or file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobRecord {
    pub task_id: String,
    pub model_id: String,
    pub state: String,
    pub bytes_transferred: i64,
    pub bytes_total: i64,
    pub error_code: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
}

/// Error code stored when a restart finds a job that never finished.
pub const INTERRUPTED_CODE: &str = "model.interrupted";
const SIZE_CAP_BATCH: i64 = 16;

pub struct AuditBegin<'a> {
    pub action: &'a str,
    pub actor: &'a str,
    pub model_id: &'a str,
    pub request_id: &'a str,
    pub org_id: Option<&'a str>,
    pub jti: Option<&'a str>,
}

#[derive(Clone)]
pub struct AuditStore {
    url: String,
    retention_days: u64,
    max_bytes: u64,
    pool: Arc<OnceCell<SqlitePool>>,
}

impl AuditStore {
    #[must_use]
    pub fn new(url: impl Into<String>, retention_days: u64) -> Self {
        Self {
            url: url.into(),
            retention_days,
            max_bytes: 0,
            pool: Arc::new(OnceCell::new()),
        }
    }

    /// Cap the logically used database size; `0` disables the cap.
    #[must_use]
    pub fn with_max_bytes(mut self, max_bytes: u64) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// Open the database, apply migrations, and purge expired audit rows.
    /// Startup calls this explicitly so a broken database fails before the
    /// listener accepts traffic.
    pub async fn initialize(&self) -> AppResult<()> {
        if self.pool.initialized() {
            return Ok(());
        }
        create_parent(&self.url)?;
        let pool = connect(&self.url).await?;
        tokio::time::timeout(Duration::from_secs(MIGRATION_TIMEOUT_SECS), migrate(&pool))
            .await
            .map_err(|_| AppError::Unavailable)??;
        recover_interrupted(&pool).await?;
        purge_older_than(&pool, self.retention_days).await?;
        enforce_size_cap(&pool, self.max_bytes).await?;
        self.pool.set(pool).map_err(|_| AppError::Internal)
    }

    /// Upsert a job snapshot; one statement, so a crash never leaves half a row.
    pub async fn save_job(&self, job: &JobRecord) -> AppResult<()> {
        let pool = self.pool.get().ok_or(AppError::Unavailable)?;
        sqlx::query(
            "INSERT INTO acquisition_job \
             (task_id, model_id, state, bytes_transferred, bytes_total, error_code, \
              started_at, finished_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, CURRENT_TIMESTAMP) \
             ON CONFLICT(task_id) DO UPDATE SET state = excluded.state, \
              bytes_transferred = excluded.bytes_transferred, \
              bytes_total = excluded.bytes_total, error_code = excluded.error_code, \
              finished_at = excluded.finished_at, updated_at = CURRENT_TIMESTAMP",
        )
        .bind(&job.task_id)
        .bind(&job.model_id)
        .bind(&job.state)
        .bind(job.bytes_transferred)
        .bind(job.bytes_total)
        .bind(&job.error_code)
        .bind(&job.started_at)
        .bind(&job.finished_at)
        .execute(pool)
        .await
        .map_err(|_| AppError::Internal)?;
        Ok(())
    }

    /// Every job of a model, when its files are deleted.
    pub async fn delete_jobs(&self, model_id: &str) -> AppResult<()> {
        let pool = self.pool.get().ok_or(AppError::Unavailable)?;
        sqlx::query("DELETE FROM acquisition_job WHERE model_id = ?1")
            .bind(model_id)
            .execute(pool)
            .await
            .map_err(|_| AppError::Internal)?;
        Ok(())
    }

    /// Most recently started job for a model, if any.
    pub async fn latest_job(&self, model_id: &str) -> AppResult<Option<JobRecord>> {
        let pool = self.pool.get().ok_or(AppError::Unavailable)?;
        let row: Option<JobRow> = sqlx::query_as(
            "SELECT task_id, model_id, state, bytes_transferred, bytes_total, error_code, \
             started_at, finished_at FROM acquisition_job WHERE model_id = ?1 \
             ORDER BY started_at DESC, rowid DESC LIMIT 1",
        )
        .bind(model_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| AppError::Internal)?;
        Ok(row.map(
            |(
                task_id,
                model_id,
                state,
                transferred,
                total,
                error_code,
                started_at,
                finished_at,
            )| JobRecord {
                task_id,
                model_id,
                state,
                bytes_transferred: transferred,
                bytes_total: total,
                error_code,
                started_at,
                finished_at,
            },
        ))
    }

    pub async fn record(&self, action: &str, actor: &str, model_id: &str) -> AppResult<()> {
        let id = self
            .begin(AuditBegin {
                action,
                actor,
                model_id,
                request_id: "",
                org_id: None,
                jti: None,
            })
            .await?;
        self.finish(id, None).await
    }

    /// Persist the intent before the side effect so a missing or broken audit
    /// store fails closed without performing an unaudited action.
    pub async fn begin(&self, event: AuditBegin<'_>) -> AppResult<i64> {
        let pool = self.pool.get().ok_or(AppError::Unavailable)?;
        let result = sqlx::query(
            "INSERT INTO audit_event \
             (action, actor, model_id, request_id, org_id, jti, outcome) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending')",
        )
        .bind(event.action)
        .bind(event.actor)
        .bind(event.model_id)
        .bind(event.request_id)
        .bind(event.org_id)
        .bind(event.jti)
        .execute(pool)
        .await
        .map_err(|_| AppError::Internal)?;
        Ok(result.last_insert_rowid())
    }

    pub async fn finish(&self, id: i64, error_code: Option<&str>) -> AppResult<()> {
        let pool = self.pool.get().ok_or(AppError::Unavailable)?;
        let outcome = if error_code.is_some() {
            "failure"
        } else {
            "success"
        };
        sqlx::query("UPDATE audit_event SET outcome = ?1, error_code = ?2 WHERE id = ?3")
            .bind(outcome)
            .bind(error_code)
            .bind(id)
            .execute(pool)
            .await
            .map_err(|_| AppError::Internal)?;
        Ok(())
    }

    pub async fn ping(&self) -> AppResult<()> {
        let pool = self.pool.get().ok_or(AppError::Unavailable)?;
        tokio::time::timeout(
            Duration::from_secs(HEALTH_TIMEOUT_SECS),
            sqlx::query("SELECT 1").execute(pool),
        )
        .await
        .map_err(|_| AppError::Unavailable)?
        .map_err(|_| AppError::Unavailable)?;
        Ok(())
    }

    pub async fn purge(&self) -> AppResult<()> {
        let pool = self.pool.get().ok_or(AppError::Unavailable)?;
        purge_older_than(pool, self.retention_days).await?;
        enforce_size_cap(pool, self.max_bytes).await.map(|_| ())
    }
}

pub async fn connect(database_url: &str) -> AppResult<SqlitePool> {
    let options = SqliteConnectOptions::from_str(database_url)
        .map_err(|_| AppError::InvalidInput)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(BUSY_TIMEOUT_SECS));
    SqlitePoolOptions::new()
        .max_connections(MAX_POOL_CONNECTIONS)
        .connect_with(options)
        .await
        .map_err(|_| AppError::Unavailable)
}

pub async fn migrate(pool: &SqlitePool) -> AppResult<()> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .map_err(|_| AppError::Internal)
}

type JobRow = (
    String,
    String,
    String,
    i64,
    i64,
    Option<String>,
    String,
    Option<String>,
);

/// Retention by age. A pending audit row or an active job is never deleted.
pub async fn purge_older_than(pool: &SqlitePool, days: u64) -> AppResult<()> {
    let cutoff = format!("-{days} days");
    sqlx::query(
        "DELETE FROM audit_event WHERE created_at < datetime('now', ?1) AND outcome != 'pending'",
    )
    .bind(&cutoff)
    .execute(pool)
    .await
    .map_err(|_| AppError::Internal)?;
    sqlx::query(
        "DELETE FROM acquisition_job WHERE updated_at < datetime('now', ?1) \
         AND state IN ('ready', 'failed', 'cancelled')",
    )
    .bind(cutoff)
    .execute(pool)
    .await
    .map_err(|_| AppError::Internal)?;
    Ok(())
}

/// Jobs that were queued or running when the process died cannot resume.
async fn recover_interrupted(pool: &SqlitePool) -> AppResult<u64> {
    let mut transaction = pool.begin().await.map_err(|_| AppError::Internal)?;
    let result = sqlx::query(
        "UPDATE acquisition_job SET state = 'failed', error_code = ?1, \
         finished_at = COALESCE(finished_at, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')), \
         updated_at = CURRENT_TIMESTAMP \
         WHERE state IN ('queued', 'downloading', 'verifying', 'extracting')",
    )
    .bind(INTERRUPTED_CODE)
    .execute(&mut *transaction)
    .await
    .map_err(|_| AppError::Internal)?;
    transaction.commit().await.map_err(|_| AppError::Internal)?;
    Ok(result.rows_affected())
}

/// Logically used bytes: allocated pages minus the free list.
pub async fn used_bytes(pool: &SqlitePool) -> AppResult<u64> {
    let (pages,): (i64,) = sqlx::query_as("PRAGMA page_count")
        .fetch_one(pool)
        .await
        .map_err(|_| AppError::Internal)?;
    let (free,): (i64,) = sqlx::query_as("PRAGMA freelist_count")
        .fetch_one(pool)
        .await
        .map_err(|_| AppError::Internal)?;
    let (size,): (i64,) = sqlx::query_as("PRAGMA page_size")
        .fetch_one(pool)
        .await
        .map_err(|_| AppError::Internal)?;
    Ok(u64::try_from((pages - free).max(0) * size).unwrap_or(u64::MAX))
}

/// Delete the oldest settled audit rows, then settled jobs, until the cap
/// holds; reclaim the space afterwards. `max_bytes == 0` disables the cap.
pub async fn enforce_size_cap(pool: &SqlitePool, max_bytes: u64) -> AppResult<u64> {
    if max_bytes == 0 {
        return Ok(0);
    }
    let mut deleted: u64 = 0;
    while used_bytes(pool).await? > max_bytes {
        let audit = sqlx::query(
            "DELETE FROM audit_event WHERE id IN (SELECT id FROM audit_event \
             WHERE outcome != 'pending' ORDER BY created_at, id LIMIT ?1)",
        )
        .bind(SIZE_CAP_BATCH)
        .execute(pool)
        .await
        .map_err(|_| AppError::Internal)?
        .rows_affected();
        let jobs = if audit == 0 {
            sqlx::query(
                "DELETE FROM acquisition_job WHERE task_id IN (SELECT task_id \
                 FROM acquisition_job WHERE state IN ('ready', 'failed', 'cancelled') \
                 ORDER BY updated_at LIMIT ?1)",
            )
            .bind(SIZE_CAP_BATCH)
            .execute(pool)
            .await
            .map_err(|_| AppError::Internal)?
            .rows_affected()
        } else {
            0
        };
        if audit + jobs == 0 {
            break;
        }
        deleted += audit + jobs;
    }
    if deleted > 0 {
        // Return the freed pages to the filesystem.
        sqlx::query("VACUUM")
            .execute(pool)
            .await
            .map_err(|_| AppError::Internal)?;
    }
    Ok(deleted)
}

fn create_parent(database_url: &str) -> AppResult<()> {
    let Some(path) = database_url.strip_prefix("sqlite://") else {
        return Err(AppError::InvalidInput);
    };
    let path = path.split('?').next().unwrap_or_default();
    if path.is_empty() || path == ":memory:" {
        return Ok(());
    }
    if let Some(parent) = Path::new(path).parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        std::fs::create_dir_all(parent).map_err(|_| AppError::Unavailable)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_outside_sqlite_are_rejected_and_memory_needs_no_parent() {
        assert!(matches!(
            create_parent("postgres://db"),
            Err(AppError::InvalidInput)
        ));
        create_parent("sqlite://:memory:").expect("memory url");
        create_parent("sqlite://").expect("empty path");
    }

    #[tokio::test]
    async fn stores_require_initialization_before_use() {
        let store = AuditStore::new("sqlite::memory:", 7);
        assert!(matches!(store.ping().await, Err(AppError::Unavailable)));
        assert!(matches!(store.purge().await, Err(AppError::Unavailable)));
        assert!(matches!(
            store
                .begin(AuditBegin {
                    action: "load",
                    actor: "operator",
                    model_id: "demo",
                    request_id: "request",
                    org_id: None,
                    jti: None,
                })
                .await,
            Err(AppError::Unavailable)
        ));
        assert!(matches!(
            store.finish(1, None).await,
            Err(AppError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn initialization_is_idempotent_and_purges() {
        let root = std::env::temp_dir().join(format!("torviello-audit-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("temp");
        let store = AuditStore::new(format!("sqlite://{}/nested/engine.db", root.display()), 7);
        store.initialize().await.expect("initialize");
        store.initialize().await.expect("idempotent");
        store.ping().await.expect("ping");
        store.purge().await.expect("purge");
        store
            .record("load", "operator", "demo")
            .await
            .expect("record");
        std::fs::remove_dir_all(root).expect("cleanup");
    }
}
