use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::api::dashboard::GroupCount;
use crate::api::equipment::MutationResult;

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "ANNUAL" => "Kế hoạch năm",
        "WEEKLY" => "Lịch tuần",
        _ => "Không rõ",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IssueDto {
    /// Số dòng trong file CSV (khớp số dòng khi mở bằng Excel); 0 = vấn đề của cả file.
    pub line: usize,
    /// "ERROR" | "WARNING" | "INFO"
    pub severity: String,
    pub message: String,
}

/// Một dòng lịch tháng có ID không khớp, được đề xuất ghép theo tên thiết bị.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RemapDto {
    pub line: usize,
    pub csv_id: String,
    pub mapped_to: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeekPreview {
    pub week: i16,
    pub range: String,
    pub devices: usize,
}

/// Kết quả xem trước (chạy thử): chưa ghi gì vào database.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ImportPreview {
    /// "ANNUAL" | "WEEKLY"
    pub kind: String,
    pub file_name: String,
    pub year: i32,
    pub year_from_file: bool,
    pub total_rows: usize,
    pub blank_rows: usize,
    pub errors: usize,
    pub warnings: usize,
    pub issues: Vec<IssueDto>,
    pub issues_truncated: bool,
    /// Kế hoạch năm: số thiết bị theo nhóm trong file.
    pub groups: Vec<GroupCount>,
    /// Lịch tuần: số thiết bị theo từng tuần trong file.
    pub weeks: Vec<WeekPreview>,
    pub remaps: Vec<RemapDto>,
    pub new_groups: i64,
    pub new_devices: usize,
    pub existing_devices: usize,
    pub plans_to_create: usize,
    pub plans_existing: usize,
    pub months_to_create: usize,
    pub schedules_to_add: i64,
    pub schedules_existing: i64,
    /// Lý do không thể nhập (nếu có). `None` = có thể nhập.
    pub blocked: Option<String>,
}

impl ImportPreview {
    pub fn blocked(kind: &str, message: impl Into<String>) -> Self {
        Self {
            kind: kind.to_string(),
            blocked: Some(message.into()),
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportLogItem {
    pub kind: String,
    pub file_name: String,
    pub year: Option<i32>,
    pub status: String,
    pub total_rows: i32,
    pub inserted_rows: i32,
    pub skipped_rows: i32,
    pub when: String,
    pub who: Option<String>,
}

// ---------------------------------------------------------------------------
// Chỉ chạy phía server
// ---------------------------------------------------------------------------

#[cfg(feature = "ssr")]
fn db_error(e: sqlx::Error) -> ServerFnError {
    eprintln!("Lỗi database: {e}");
    ServerFnError::new("Lỗi hệ thống, vui lòng thử lại sau.")
}

#[cfg(feature = "ssr")]
const DENIED: &str = "Chỉ quản trị viên được nhập dữ liệu, hoặc phiên đăng nhập đã hết hạn.";

/// Xem trước việc nhập một file CSV (chạy thử toàn bộ rồi hoàn tác, chưa ghi gì). Chỉ Admin.
/// `kind` là "ANNUAL" hoặc "WEEKLY"; `year` rỗng = tự nhận từ file (chỉ kế hoạch năm).
#[server]
pub async fn preview_import(
    kind: String,
    year: String,
    file_name: String,
    text: String,
) -> Result<ImportPreview, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::db;
    use crate::server::import::service as svc;

    let Ok(user) = require_admin().await else {
        return Ok(ImportPreview::blocked(&kind, DENIED));
    };
    let Some(k) = svc::parse_kind(&kind) else {
        return Ok(ImportPreview::blocked(&kind, "Loại file không hợp lệ."));
    };
    let year_arg = match svc::parse_year_arg(&year) {
        Ok(y) => y,
        Err(m) => return Ok(ImportPreview::blocked(&kind, m)),
    };
    svc::preview(db::pool(), user.id, k, year_arg, &file_name, &text)
        .await
        .map_err(db_error)
}

/// Nhập file CSV vào database. Chỉ Admin. Server kiểm tra lại file từ đầu, không dựa vào kết quả xem trước.
/// `accept_remap` phải là true nếu có dòng lịch tuần được ghép theo tên.
#[server]
pub async fn commit_import(
    kind: String,
    year: String,
    file_name: String,
    text: String,
    accept_remap: bool,
) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::db;
    use crate::server::import::service as svc;
    use crate::server::import::writer::ImportError;

    let Ok(user) = require_admin().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let Some(k) = svc::parse_kind(&kind) else {
        return Ok(MutationResult::failure("Loại file không hợp lệ."));
    };
    let year_arg = match svc::parse_year_arg(&year) {
        Ok(y) => y,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    match svc::commit(db::pool(), user.id, k, year_arg, &file_name, &text, accept_remap).await {
        Ok(message) => Ok(MutationResult { ok: true, message, code: String::new() }),
        Err(ImportError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// 20 lần nhập gần nhất. Chỉ Admin.
#[server]
pub async fn list_imports() -> Result<Vec<ImportLogItem>, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::db;

    require_admin().await?;
    type Row = (String, String, Option<i32>, String, i32, i32, i32, String, Option<String>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT l.kind, l.file_name, l.plan_year, l.status, l.total_rows, l.inserted_rows, l.skipped_rows, \
                to_char(l.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'DD/MM/YYYY HH24:MI'), \
                u.full_name \
         FROM import_logs l LEFT JOIN users u ON u.id = l.user_id \
         ORDER BY l.created_at DESC LIMIT 20",
    )
    .fetch_all(db::pool())
    .await
    .map_err(db_error)?;

    Ok(rows
        .into_iter()
        .map(
            |(kind, file_name, year, status, total_rows, inserted_rows, skipped_rows, when, who)| ImportLogItem {
                kind,
                file_name,
                year,
                status,
                total_rows,
                inserted_rows,
                skipped_rows,
                when,
                who,
            },
        )
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_labels() {
        assert_eq!(kind_label("ANNUAL"), "Kế hoạch năm");
        assert_eq!(kind_label("WEEKLY"), "Lịch tuần");
        assert_eq!(kind_label("khác"), "Không rõ");
    }

    #[test]
    fn blocked_preview_carries_only_the_reason() {
        let p = ImportPreview::blocked("ANNUAL", "Lý do");
        assert_eq!(p.kind, "ANNUAL");
        assert_eq!(p.blocked.as_deref(), Some("Lý do"));
        assert_eq!(p.total_rows, 0);
        assert!(p.issues.is_empty());
    }
}