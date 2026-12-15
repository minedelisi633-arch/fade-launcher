-- Coklu hesap destegi.
-- Tokenlar `secret` kolonunda, Windows DPAPI ile sifrelenmis hesap JSON'u olarak durur.
-- Profil istege bagli olarak belirli bir hesaba baglanabilir.

ALTER TABLE instances ADD COLUMN account_id TEXT;

CREATE TABLE IF NOT EXISTS accounts (
    id           TEXT PRIMARY KEY NOT NULL,
    kind         TEXT NOT NULL,
    name         TEXT NOT NULL,
    uuid         TEXT NOT NULL,
    skin_url     TEXT,
    client_id    TEXT,
    secret       TEXT NOT NULL,
    is_default   INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL DEFAULT (datetime('now')),
    last_used_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_accounts_name ON accounts (name);
