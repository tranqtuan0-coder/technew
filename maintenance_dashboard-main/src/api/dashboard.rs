use leptos::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroupCount {
    pub name: String,
    pub count: i64,
}

/// Số liệu từ kế hoạch năm (T1..T12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnnualStats {
    /// Năm này đã có kế hoạch năm chưa?
    pub has_plan: bool,
    /// Số thiết bị có ít nhất một tháng bảo trì trong năm.
    pub year_devices: i64,
    /// Tổng số lượt bảo trì (số ô "X") trong năm.
    pub year_marks: i64,
    /// Số thiết bị cần bảo trì trong tháng đang chọn.
    pub month_devices: i64,
}

/// Số liệu từ lịch tuần (tuần ISO). Tháng của một tuần tính theo ngày thứ Năm của tuần đó.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeeklyStats {
    pub year_devices: i64,
    pub year_entries: i64,
    pub month_devices: i64,
    pub month_entries: i64,
}

/// Số liệu từ các lần thực hiện bảo trì thực tế.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExecutionStats {
    pub total: i64,
    pub completed: i64,
    /// Đã lên kế hoạch hoặc đang thực hiện, chưa hoàn thành.
    pub open: i64,
    /// Chưa hoàn thành và ngày dự kiến đã qua.
    pub overdue: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpcomingItem {
    pub code: String,
    pub name: String,
    pub group_name: String,
    pub week_label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecentItem {
    pub summary: Option<String>,
    pub when: String,
    pub who: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DashboardData {
    pub year: i32,
    pub month: i32,
    pub equipment_total: i64,
    pub groups: Vec<GroupCount>,
    pub annual: AnnualStats,
    pub weekly: WeeklyStats,
    pub executions: ExecutionStats,
    /// Lịch tuần đã kết thúc nhưng chưa có kết quả thực hiện nào.
    pub stale_schedules: i64,
    /// 12 phần tử: số thiết bị cần bảo trì mỗi tháng theo kế hoạch năm.
    pub monthly_plan: Vec<i64>,
    pub upcoming: Vec<UpcomingItem>,
    pub recent: Vec<RecentItem>,
}

#[cfg(feature = "ssr")]
fn db_error(e: sqlx::Error) -> ServerFnError {
    eprintln!("Lỗi database: {e}");
    ServerFnError::new("Lỗi hệ thống, vui lòng thử lại sau.")
}

/// Một câu SQL trả về mọi con số cần thiết (một lần gọi qua mạng thay vì mười mấy lần).
/// $1 = năm, $2 = tháng, $3 = ngày hôm nay (giờ Việt Nam).
#[cfg(feature = "ssr")]
const NUMBERS_SQL: &str = "
SELECT
  (SELECT count(*) FROM equipment WHERE deleted_at IS NULL),
  (SELECT count(DISTINCT p.equipment_id)
     FROM maintenance_plans p
     JOIN plan_months m ON m.plan_id = p.id
     JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL
    WHERE p.year = $1::int4),
  (SELECT count(*)
     FROM maintenance_plans p
     JOIN plan_months m ON m.plan_id = p.id
     JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL
    WHERE p.year = $1::int4),
  EXISTS (SELECT 1 FROM maintenance_plans WHERE year = $1::int4),
  (SELECT count(DISTINCT s.equipment_id)
     FROM maintenance_schedules s
     JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL
    WHERE EXTRACT(YEAR FROM s.week_start + 3)::int4 = $1::int4),
  (SELECT count(*)
     FROM maintenance_schedules s
     JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL
    WHERE EXTRACT(YEAR FROM s.week_start + 3)::int4 = $1::int4),
  (SELECT count(DISTINCT s.equipment_id)
     FROM maintenance_schedules s
     JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL
    WHERE EXTRACT(YEAR FROM s.week_start + 3)::int4 = $1::int4
      AND EXTRACT(MONTH FROM s.week_start + 3)::int4 = $2::int4),
  (SELECT count(*)
     FROM maintenance_schedules s
     JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL
    WHERE EXTRACT(YEAR FROM s.week_start + 3)::int4 = $1::int4
      AND EXTRACT(MONTH FROM s.week_start + 3)::int4 = $2::int4),
  (SELECT count(*) FROM maintenance_executions
    WHERE EXTRACT(YEAR FROM planned_date)::int4 = $1::int4),
  (SELECT count(*) FROM maintenance_executions
    WHERE EXTRACT(YEAR FROM planned_date)::int4 = $1::int4 AND status = 'COMPLETED'),
  (SELECT count(*) FROM maintenance_executions
    WHERE EXTRACT(YEAR FROM planned_date)::int4 = $1::int4
      AND status IN ('PLANNED', 'IN_PROGRESS')),
  (SELECT count(*) FROM maintenance_executions
    WHERE EXTRACT(YEAR FROM planned_date)::int4 = $1::int4
      AND status IN ('PLANNED', 'IN_PROGRESS') AND planned_date < $3::date),
  (SELECT count(*) FROM maintenance_schedules s
    WHERE s.week_start + 6 < $3::date
      AND NOT EXISTS (SELECT 1 FROM maintenance_executions x WHERE x.schedule_id = s.id))
";

/// Số liệu tổng quan theo năm và tháng. `month = None` nghĩa là tháng hiện tại (giờ Việt Nam).
/// Mọi vai trò đã đăng nhập đều được xem.
#[server(name = GetDashboardData)]
pub async fn dashboard_data(year: i32, month: Option<i32>) -> Result<DashboardData, ServerFnError> {
    use chrono::{Datelike, Duration, NaiveDate};

    use crate::api::auth::require_user;
    use crate::server::db;

    require_user().await?;
    if !(2000..=2100).contains(&year) {
        return Err(ServerFnError::new("Năm không hợp lệ"));
    }
    if let Some(m) = month {
        if !(1..=12).contains(&m) {
            return Err(ServerFnError::new("Tháng không hợp lệ"));
        }
    }
    let pool = db::pool();

    // "Hôm nay" theo giờ Việt Nam, do database tính
    let today: NaiveDate =
        sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date")
            .fetch_one(pool)
            .await
            .map_err(db_error)?;
    let month = month.unwrap_or(today.month() as i32);

    let n: (i64, i64, i64, bool, i64, i64, i64, i64, i64, i64, i64, i64, i64) =
        sqlx::query_as(NUMBERS_SQL)
            .bind(year)
            .bind(month)
            .bind(today)
            .fetch_one(pool)
            .await
            .map_err(db_error)?;

    let group_rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT g.name, count(*) \
         FROM equipment e JOIN equipment_groups g ON g.id = e.group_id \
         WHERE e.deleted_at IS NULL \
         GROUP BY g.name ORDER BY count(*) DESC, g.name",
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)?;

    let monthly_rows: Vec<(i32, i64)> = sqlx::query_as(
        "SELECT m.month::int4, count(DISTINCT p.equipment_id) \
         FROM maintenance_plans p \
         JOIN plan_months m ON m.plan_id = p.id \
         JOIN equipment e ON e.id = p.equipment_id AND e.deleted_at IS NULL \
         WHERE p.year = $1 GROUP BY m.month",
    )
    .bind(year)
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    let mut monthly_plan = vec![0i64; 12];
    for (m, count) in monthly_rows {
        if (1..=12).contains(&m) {
            monthly_plan[(m - 1) as usize] = count;
        }
    }

    // Các tuần chưa kết thúc (tính từ hôm nay), chưa có kết quả hoàn thành
    let upcoming_rows: Vec<(String, String, String, i16, NaiveDate)> = sqlx::query_as(
        "SELECT e.code, e.name, g.name, s.iso_week, s.week_start \
         FROM maintenance_schedules s \
         JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL \
         JOIN equipment_groups g ON g.id = e.group_id \
         WHERE s.week_start + 6 >= $1::date \
           AND NOT EXISTS (SELECT 1 FROM maintenance_executions x \
                           WHERE x.schedule_id = s.id AND x.status = 'COMPLETED') \
         ORDER BY s.week_start, e.code LIMIT 8",
    )
    .bind(today)
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    let upcoming = upcoming_rows
        .into_iter()
        .map(|(code, name, group_name, week, start)| {
            let end = start.checked_add_signed(Duration::days(6)).unwrap_or(start);
            UpcomingItem {
                code,
                name,
                group_name,
                week_label: format!(
                    "Tuần {week} · {} – {}",
                    start.format("%d/%m"),
                    end.format("%d/%m/%Y")
                ),
            }
        })
        .collect();

    // Sự kiện tài khoản (entity_type = 'user') là thông tin quản trị nên không hiện ở đây
    let recent_rows: Vec<(Option<String>, String, Option<String>)> = sqlx::query_as(
        "SELECT h.summary, \
                to_char(h.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'DD/MM/YYYY HH24:MI'), \
                u.full_name \
         FROM maintenance_history h LEFT JOIN users u ON u.id = h.user_id \
         WHERE h.entity_type <> 'user' \
         ORDER BY h.created_at DESC LIMIT 6",
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    let recent = recent_rows
        .into_iter()
        .map(|(summary, when, who)| RecentItem { summary, when, who })
        .collect();

    let month_devices = monthly_plan[(month - 1) as usize];

    Ok(DashboardData {
        year,
        month,
        equipment_total: n.0,
        groups: group_rows
            .into_iter()
            .map(|(name, count)| GroupCount { name, count })
            .collect(),
        annual: AnnualStats {
            has_plan: n.3,
            year_devices: n.1,
            year_marks: n.2,
            month_devices,
        },
        weekly: WeeklyStats {
            year_devices: n.4,
            year_entries: n.5,
            month_devices: n.6,
            month_entries: n.7,
        },
        executions: ExecutionStats {
            total: n.8,
            completed: n.9,
            open: n.10,
            overdue: n.11,
        },
        stale_schedules: n.12,
        monthly_plan,
        upcoming,
        recent,
    })
}