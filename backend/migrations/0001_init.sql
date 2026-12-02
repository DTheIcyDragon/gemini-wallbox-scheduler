CREATE TABLE IF NOT EXISTS settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    wallbox_host TEXT NOT NULL DEFAULT '',
    wallbox_name TEXT NOT NULL DEFAULT 'Gemini Wallbox',
    max_ampere INTEGER NOT NULL DEFAULT 16,
    poll_interval_secs INTEGER NOT NULL DEFAULT 10,
    timezone TEXT NOT NULL DEFAULT 'Europe/Berlin',
    auth_enabled INTEGER NOT NULL DEFAULT 0,
    auth_password_hash TEXT,
    session_secret TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS fallback_profile (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    amp INTEGER,
    psm INTEGER,
    frc INTEGER,
    dwo_mode TEXT NOT NULL DEFAULT 'inherit',
    dwo_wh REAL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS weekly_schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    priority INTEGER NOT NULL DEFAULT 10,
    color TEXT NOT NULL DEFAULT '#3b82f6',
    days_mask INTEGER NOT NULL,
    start_minute INTEGER NOT NULL,
    end_minute INTEGER NOT NULL,
    amp INTEGER,
    psm INTEGER,
    frc INTEGER,
    dwo_mode TEXT NOT NULL DEFAULT 'inherit',
    dwo_wh REAL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS one_off_schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    priority INTEGER NOT NULL DEFAULT 100,
    color TEXT NOT NULL DEFAULT '#f59e0b',
    start_at TEXT NOT NULL,
    end_at TEXT NOT NULL,
    amp INTEGER,
    psm INTEGER,
    frc INTEGER,
    dwo_mode TEXT NOT NULL DEFAULT 'inherit',
    dwo_wh REAL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scheduler_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    paused_indefinitely INTEGER NOT NULL DEFAULT 0,
    paused_until TEXT,
    pause_until_next_change INTEGER NOT NULL DEFAULT 0,
    pause_baseline_sync_key TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS notification_config (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    notify_on_error INTEGER NOT NULL DEFAULT 1,
    notify_on_recovery INTEGER NOT NULL DEFAULT 1,
    notify_on_switch INTEGER NOT NULL DEFAULT 0,
    webhook_enabled INTEGER NOT NULL DEFAULT 0,
    webhook_url TEXT NOT NULL DEFAULT '',
    webhook_format TEXT NOT NULL DEFAULT 'generic',
    webhook_secret TEXT NOT NULL DEFAULT '',
    ntfy_enabled INTEGER NOT NULL DEFAULT 0,
    ntfy_url TEXT NOT NULL DEFAULT 'https://ntfy.sh',
    ntfy_topic TEXT NOT NULL DEFAULT '',
    ntfy_token TEXT NOT NULL DEFAULT '',
    telegram_enabled INTEGER NOT NULL DEFAULT 0,
    telegram_bot_token TEXT NOT NULL DEFAULT '',
    telegram_chat_id TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp TEXT NOT NULL,
    category TEXT NOT NULL,
    level TEXT NOT NULL,
    title TEXT NOT NULL,
    details_json TEXT
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_ts ON audit_logs(timestamp DESC);
CREATE INDEX IF NOT EXISTS idx_audit_logs_cat_ts ON audit_logs(category, timestamp DESC);

INSERT OR IGNORE INTO settings (
    id, wallbox_host, wallbox_name, max_ampere, poll_interval_secs,
    timezone, auth_enabled, auth_password_hash, session_secret, updated_at
) VALUES (
    1, '', 'Gemini Wallbox', 16, 10,
    'Europe/Berlin', 0, NULL, '', strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
);

INSERT OR IGNORE INTO fallback_profile (
    id, amp, psm, frc, dwo_mode, dwo_wh, updated_at
) VALUES (
    1, NULL, NULL, NULL, 'inherit', NULL, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
);

INSERT OR IGNORE INTO scheduler_state (
    id, paused_indefinitely, paused_until, pause_until_next_change, pause_baseline_sync_key, updated_at
) VALUES (
    1, 0, NULL, 0, NULL, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
);

INSERT OR IGNORE INTO notification_config (
    id, notify_on_error, notify_on_recovery, notify_on_switch,
    webhook_enabled, webhook_url, webhook_format, webhook_secret,
    ntfy_enabled, ntfy_url, ntfy_topic, ntfy_token,
    telegram_enabled, telegram_bot_token, telegram_chat_id, updated_at
) VALUES (
    1, 1, 1, 0,
    0, '', 'generic', '',
    0, 'https://ntfy.sh', '', '',
    0, '', '', strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
);
