-- Thời điểm đăng nhập gần nhất (để Admin biết ai chưa từng đăng nhập)
ALTER TABLE users ADD COLUMN last_login_at TIMESTAMPTZ;

-- Nhật ký tải dữ liệu: ai tải bộ dữ liệu nào, lúc nào, với bộ lọc nào
CREATE TABLE export_logs (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID        REFERENCES users (id),
    dataset    TEXT        NOT NULL,
    format     TEXT        NOT NULL,
    row_count  INTEGER     NOT NULL,
    params     JSONB       NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT export_logs_format_check CHECK (format IN ('csv', 'xlsx'))
);

CREATE INDEX export_logs_created_idx ON export_logs (created_at DESC);
CREATE INDEX export_logs_user_idx    ON export_logs (user_id);

-- Chỉ được thêm mới, không được sửa hay xóa
CREATE OR REPLACE FUNCTION forbid_log_changes()
RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'Nhật ký chỉ được thêm mới, không được sửa hoặc xóa';
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER export_logs_append_only
    BEFORE UPDATE OR DELETE ON export_logs
    FOR EACH ROW EXECUTE FUNCTION forbid_log_changes();