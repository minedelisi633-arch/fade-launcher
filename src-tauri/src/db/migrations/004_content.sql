-- Profillere kurulan mod, resource pack ve shader kayitlari.
-- Dosya adi ve goreli yol, profilin oyun klasorune gore tutulur.

CREATE TABLE IF NOT EXISTS content (
    id             TEXT PRIMARY KEY NOT NULL,
    instance_id    TEXT NOT NULL,
    project_id     TEXT NOT NULL,
    version_id     TEXT NOT NULL,
    project_type   TEXT NOT NULL,
    name           TEXT NOT NULL,
    filename       TEXT NOT NULL,
    relative_path  TEXT NOT NULL,
    icon_url       TEXT,
    version_number TEXT NOT NULL,
    enabled        INTEGER NOT NULL DEFAULT 1,
    source         TEXT NOT NULL DEFAULT 'modrinth',
    installed_at   TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (instance_id, project_id, project_type)
);

CREATE INDEX IF NOT EXISTS idx_content_instance ON content (instance_id);
