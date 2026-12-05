-- Hàm dùng chung: tự cập nhật cột updated_at mỗi khi một dòng được sửa
CREATE OR REPLACE FUNCTION set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- ============ Người dùng ============
CREATE TABLE users (
    id                   UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    username             TEXT        NOT NULL,
    full_name            TEXT        NOT NULL,
    password_hash        TEXT        NOT NULL,
    role                 TEXT        NOT NULL DEFAULT 'VIEWER',
    must_change_password BOOLEAN     NOT NULL DEFAULT TRUE,
    is_active            BOOLEAN     NOT NULL DEFAULT TRUE,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_username_key UNIQUE (username),
    CONSTRAINT users_username_format CHECK (username ~ '^[a-z0-9._-]{3,32}$'),
    CONSTRAINT users_role_check CHECK (role IN ('ADMIN', 'EDITOR', 'VIEWER'))
);

CREATE TRIGGER users_set_updated_at
    BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============ Nhóm thiết bị ============
CREATE TABLE equipment_groups (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    name       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT equipment_groups_name_key UNIQUE (name),
    CONSTRAINT equipment_groups_name_not_blank CHECK (btrim(name) <> '')
);

CREATE TRIGGER equipment_groups_set_updated_at
    BEFORE UPDATE ON equipment_groups
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============ Thiết bị ============
-- id là khóa nội bộ; "ID THIẾT BỊ" trong file CSV được lưu ở cột code
CREATE TABLE equipment (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    code             TEXT        NOT NULL,
    name             TEXT        NOT NULL,
    group_id         UUID        NOT NULL REFERENCES equipment_groups (id),
    location         TEXT,
    model_code       TEXT,
    type_label       TEXT,
    frequency_label  TEXT        NOT NULL,
    frequency_months INTEGER,
    deleted_at       TIMESTAMPTZ,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT equipment_code_not_blank CHECK (btrim(code) <> ''),
    CONSTRAINT equipment_name_not_blank CHECK (btrim(name) <> ''),
    CONSTRAINT equipment_frequency_months_check
        CHECK (frequency_months IS NULL OR frequency_months BETWEEN 1 AND 12)
);

-- Mã thiết bị chỉ cần duy nhất trong số thiết bị CHƯA bị ẩn
CREATE UNIQUE INDEX equipment_code_active_key ON equipment (code) WHERE deleted_at IS NULL;
CREATE INDEX equipment_group_idx     ON equipment (group_id);
CREATE INDEX equipment_location_idx  ON equipment (location);
CREATE INDEX equipment_frequency_idx ON equipment (frequency_label);
CREATE INDEX equipment_name_idx      ON equipment (lower(name));

CREATE TRIGGER equipment_set_updated_at
    BEFORE UPDATE ON equipment
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();