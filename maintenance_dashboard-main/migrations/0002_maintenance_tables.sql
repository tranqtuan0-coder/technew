-- ============ Kế hoạch năm: mỗi thiết bị một dòng cho mỗi năm ============
CREATE TABLE maintenance_plans (
    id           UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    equipment_id UUID        NOT NULL REFERENCES equipment (id),
    year         INTEGER     NOT NULL,
    source       TEXT        NOT NULL DEFAULT 'MANUAL',
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT maintenance_plans_equipment_year_key UNIQUE (equipment_id, year),
    CONSTRAINT maintenance_plans_year_check CHECK (year BETWEEN 2000 AND 2100),
    CONSTRAINT maintenance_plans_source_check CHECK (source IN ('IMPORT', 'MANUAL', 'COPIED'))
);

CREATE TRIGGER maintenance_plans_set_updated_at
    BEFORE UPDATE ON maintenance_plans
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Các tháng có kế hoạch (tương ứng ô "X" của T1..T12). Có dòng = có kế hoạch.
CREATE TABLE plan_months (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    plan_id    UUID        NOT NULL REFERENCES maintenance_plans (id) ON DELETE CASCADE,
    month      SMALLINT    NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT plan_months_plan_month_key UNIQUE (plan_id, month),
    CONSTRAINT plan_months_month_check CHECK (month BETWEEN 1 AND 12)
);

CREATE TRIGGER plan_months_set_updated_at
    BEFORE UPDATE ON plan_months
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============ Lịch tuần: độc lập với kế hoạch năm ============
-- Tuần theo chuẩn ISO 8601: week_start luôn là thứ Hai của tuần đó
CREATE TABLE maintenance_schedules (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    equipment_id  UUID        NOT NULL REFERENCES equipment (id),
    week_year     INTEGER     NOT NULL,
    iso_week      SMALLINT    NOT NULL,
    week_start    DATE        NOT NULL,
    form          TEXT,
    note          TEXT,
    source        TEXT        NOT NULL DEFAULT 'MANUAL',
    plan_month_id UUID        REFERENCES plan_months (id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT maintenance_schedules_equipment_week_key UNIQUE (equipment_id, week_year, iso_week),
    CONSTRAINT maintenance_schedules_week_check CHECK (iso_week BETWEEN 1 AND 53),
    CONSTRAINT maintenance_schedules_source_check CHECK (source IN ('IMPORT', 'MANUAL', 'FROM_ANNUAL')),
    -- Ba cột năm, tuần, ngày bắt đầu phải khớp nhau theo ISO, tránh lưu nhầm
    CONSTRAINT maintenance_schedules_iso_consistent CHECK (
        EXTRACT(ISODOW FROM week_start) = 1
        AND EXTRACT(ISOYEAR FROM week_start)::INTEGER = week_year
        AND EXTRACT(WEEK FROM week_start)::INTEGER = iso_week
    )
);

CREATE INDEX maintenance_schedules_week_idx ON maintenance_schedules (week_year, iso_week);

CREATE TRIGGER maintenance_schedules_set_updated_at
    BEFORE UPDATE ON maintenance_schedules
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============ Lần thực hiện bảo trì thực tế (khác với kế hoạch) ============
-- "Quá hạn" không lưu ở đây: được tính khi truy vấn (ngày dự kiến đã qua và chưa hoàn thành)
CREATE TABLE maintenance_executions (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    equipment_id  UUID        NOT NULL REFERENCES equipment (id),
    plan_month_id UUID        REFERENCES plan_months (id) ON DELETE SET NULL,
    schedule_id   UUID        REFERENCES maintenance_schedules (id) ON DELETE SET NULL,
    planned_date  DATE        NOT NULL,
    actual_date   DATE,
    status        TEXT        NOT NULL DEFAULT 'PLANNED',
    assignee_id   UUID        REFERENCES users (id) ON DELETE SET NULL,
    note          TEXT,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT maintenance_executions_status_check
        CHECK (status IN ('PLANNED', 'IN_PROGRESS', 'COMPLETED', 'CANCELLED')),
    CONSTRAINT maintenance_executions_completed_needs_date
        CHECK (status <> 'COMPLETED' OR actual_date IS NOT NULL)
);

CREATE INDEX maintenance_executions_equipment_idx ON maintenance_executions (equipment_id, planned_date);
CREATE INDEX maintenance_executions_planned_idx   ON maintenance_executions (planned_date);
CREATE INDEX maintenance_executions_status_idx    ON maintenance_executions (status);
CREATE INDEX maintenance_executions_assignee_idx  ON maintenance_executions (assignee_id);

CREATE TRIGGER maintenance_executions_set_updated_at
    BEFORE UPDATE ON maintenance_executions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();