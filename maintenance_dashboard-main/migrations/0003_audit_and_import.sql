-- ============ Nhật ký thay đổi (audit log): chỉ được thêm, không được sửa hay xóa ============
CREATE TABLE maintenance_history (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID        REFERENCES users (id),
    entity_type TEXT        NOT NULL,
    entity_id   UUID,
    action      TEXT        NOT NULL,
    summary     TEXT,
    before_data JSONB,
    after_data  JSONB,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT maintenance_history_action_check
        CHECK (action IN ('CREATE', 'UPDATE', 'DELETE', 'IMPORT'))
);

CREATE INDEX maintenance_history_entity_idx  ON maintenance_history (entity_type, entity_id);
CREATE INDEX maintenance_history_created_idx ON maintenance_history (created_at DESC);
CREATE INDEX maintenance_history_user_idx    ON maintenance_history (user_id);

CREATE OR REPLACE FUNCTION forbid_history_changes()
RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'maintenance_history chỉ được thêm mới, không được sửa hoặc xóa';
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER maintenance_history_append_only
    BEFORE UPDATE OR DELETE ON maintenance_history
    FOR EACH ROW EXECUTE FUNCTION forbid_history_changes();

-- ============ Nhật ký nhập dữ liệu từ CSV ============
CREATE TABLE import_logs (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id       UUID        REFERENCES users (id),
    kind          TEXT        NOT NULL,
    file_name     TEXT        NOT NULL,
    plan_year     INTEGER,
    status        TEXT        NOT NULL DEFAULT 'COMMITTED',
    total_rows    INTEGER     NOT NULL DEFAULT 0,
    inserted_rows INTEGER     NOT NULL DEFAULT 0,
    updated_rows  INTEGER     NOT NULL DEFAULT 0,
    skipped_rows  INTEGER     NOT NULL DEFAULT 0,
    error_rows    INTEGER     NOT NULL DEFAULT 0,
    issues        JSONB       NOT NULL DEFAULT '[]'::jsonb,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT import_logs_kind_check CHECK (kind IN ('ANNUAL', 'WEEKLY')),
    CONSTRAINT import_logs_status_check CHECK (status IN ('COMMITTED', 'FAILED'))
);

CREATE INDEX import_logs_created_idx ON import_logs (created_at DESC);