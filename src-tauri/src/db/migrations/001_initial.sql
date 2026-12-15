-- Fade Launcher temel semasi.
-- Ayarlar anahtar/deger olarak saklanir; tokenlar bu tabloda tutulmaz.

CREATE TABLE IF NOT EXISTS settings (
    key        TEXT PRIMARY KEY NOT NULL,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS instances (
    id               TEXT PRIMARY KEY NOT NULL,
    name             TEXT NOT NULL,
    minecraft_version TEXT NOT NULL,
    loader           TEXT NOT NULL DEFAULT 'vanilla',
    loader_version   TEXT,
    game_directory   TEXT NOT NULL,
    java_path        TEXT,
    memory_min_mb    INTEGER NOT NULL DEFAULT 1024,
    memory_max_mb    INTEGER NOT NULL DEFAULT 4096,
    created_at       TEXT NOT NULL DEFAULT (datetime('now')),
    last_played_at   TEXT
);

CREATE INDEX IF NOT EXISTS idx_instances_last_played
    ON instances (last_played_at DESC);
