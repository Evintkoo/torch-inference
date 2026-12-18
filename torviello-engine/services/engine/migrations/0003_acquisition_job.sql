-- Copyright (c) 2026 Torviello.
-- Forward-only. Durable acquisition job history (no secrets, no URLs, no file names).
CREATE TABLE IF NOT EXISTS acquisition_job (
    task_id TEXT PRIMARY KEY NOT NULL,
    model_id TEXT NOT NULL,
    state TEXT NOT NULL,
    bytes_transferred INTEGER NOT NULL DEFAULT 0,
    bytes_total INTEGER NOT NULL DEFAULT 0,
    error_code TEXT,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_acquisition_job_model ON acquisition_job (model_id, started_at);
CREATE INDEX IF NOT EXISTS idx_acquisition_job_updated ON acquisition_job (updated_at);
