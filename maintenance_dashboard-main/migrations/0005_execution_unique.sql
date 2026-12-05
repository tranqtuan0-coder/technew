-- Mỗi lịch tuần có tối đa một bản ghi thực hiện (kế hoạch ≠ thực hiện, nhưng 1 lịch ↔ 1 kết quả)
CREATE UNIQUE INDEX maintenance_executions_schedule_key
    ON maintenance_executions (schedule_id)
    WHERE schedule_id IS NOT NULL;