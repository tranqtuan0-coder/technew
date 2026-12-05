-- Event Visual business tables. Authentication tables are owned by migrations 0001/0004.
CREATE TABLE IF NOT EXISTS events (
    id          BIGSERIAL PRIMARY KEY,
    event_key   TEXT        NOT NULL UNIQUE,
    contract_no TEXT,
    appendix_no TEXT,
    revision    INTEGER     NOT NULL DEFAULT 1,
    event_date  DATE        NOT NULL,
    slot        INTEGER     NOT NULL CHECK (slot IN (8, 11, 18)),
    event_type  TEXT        NOT NULL DEFAULT '',
    event_name  TEXT        NOT NULL DEFAULT '',
    guide_info  TEXT        NOT NULL DEFAULT '',
    setup_time  TEXT        NOT NULL DEFAULT '',
    event_time  TEXT        NOT NULL DEFAULT '',
    event_start TIME,
    event_end   TIME,
    location    TEXT        NOT NULL DEFAULT '',
    technical   TEXT        NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    pdf         BYTEA
);
CREATE INDEX IF NOT EXISTS events_date_idx ON events(event_date);

CREATE TABLE IF NOT EXISTS processed_mails (
    uidl         TEXT        PRIMARY KEY,
    processed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS banquet_events (
    id             BIGSERIAL PRIMARY KEY,
    event_date     DATE        NOT NULL,
    time_text      TEXT        NOT NULL DEFAULT '',
    start_minutes  INTEGER     NOT NULL DEFAULT 660,
    event_name     TEXT        NOT NULL DEFAULT '',
    hall           TEXT        NOT NULL DEFAULT '',
    guests         TEXT        NOT NULL DEFAULT '',
    synced_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS banquet_events_date_idx ON banquet_events(event_date);
