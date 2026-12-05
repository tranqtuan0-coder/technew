use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::api::equipment::MutationResult;
use crate::api::execution::AssigneeOption;

pub const ROLES: [&str; 3] = ["ADMIN", "EDITOR", "VIEWER"];
pub const AUDIT_ENTITIES: [&str; 4] = ["equipment", "user", "import_log", "annual_plan"];
pub const AUDIT_ACTIONS: [&str; 4] = ["CREATE", "UPDATE", "DELETE", "IMPORT"];
pub const DEFAULT_AUDIT_PAGE_SIZE: i64 = 50;

pub fn role_label(role: &str) -> &'static str {
    match role {
        "ADMIN" => "Quản trị viên",
        "EDITOR" => "Biên tập viên",
        "VIEWER" => "Chỉ xem",
        _ => "Không rõ",
    }
}

/// Viết trọn chuỗi class để Tailwind nhận ra.
pub fn role_badge_class(role: &str) -> &'static str {
    match role {
        "ADMIN" => "inline-flex items-center whitespace-nowrap rounded-full bg-cyan-400/15 px-2.5 py-1 text-xs font-medium text-cyan-300",
        "EDITOR" => "inline-flex items-center whitespace-nowrap rounded-full bg-violet-400/15 px-2.5 py-1 text-xs font-medium text-violet-300",
        _ => "inline-flex items-center whitespace-nowrap rounded-full bg-slate-400/15 px-2.5 py-1 text-xs font-medium text-slate-300",
    }
}

pub fn entity_label(entity: &str) -> &'static str {
    match entity {
        "equipment" => "Thiết bị",
        "user" => "Tài khoản",
        "import_log" => "Nhập dữ liệu",
        "annual_plan" => "Kế hoạch năm",
        _ => "Khác",
    }
}

pub fn action_label(action: &str) -> &'static str {
    match action {
        "CREATE" => "Thêm",
        "UPDATE" => "Sửa",
        "DELETE" => "Ẩn / xóa",
        "IMPORT" => "Nhập",
        _ => "Khác",
    }
}

pub fn action_badge_class(action: &str) -> &'static str {
    match action {
        "CREATE" => "inline-flex items-center whitespace-nowrap rounded-full bg-emerald-400/15 px-2.5 py-1 text-xs font-medium text-emerald-300",
        "UPDATE" => "inline-flex items-center whitespace-nowrap rounded-full bg-amber-400/15 px-2.5 py-1 text-xs font-medium text-amber-300",
        "DELETE" => "inline-flex items-center whitespace-nowrap rounded-full bg-rose-400/15 px-2.5 py-1 text-xs font-medium text-rose-300",
        _ => "inline-flex items-center whitespace-nowrap rounded-full bg-blue-400/15 px-2.5 py-1 text-xs font-medium text-blue-300",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountItem {
    pub id: String,
    pub username: String,
    pub full_name: String,
    pub role: String,
    pub must_change_password: bool,
    pub is_active: bool,
    /// Chuỗi rỗng = chưa từng đăng nhập.
    pub last_login: String,
    pub created: String,
    /// Tài khoản này chính là người đang xem.
    pub is_me: bool,
        /// Số phút còn bị khóa đăng nhập do nhập sai nhiều lần; 0 = không bị khóa.
    pub lock_minutes: i64,
}

/// Kết quả tạo tài khoản hoặc đặt lại mật khẩu. `temp_password` chỉ có khi thành công và chỉ hiện một lần.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountResult {
    pub ok: bool,
    pub message: String,
    pub temp_password: String,
}

impl AccountResult {
    pub fn failure(message: impl Into<String>) -> Self {
        Self { ok: false, message: message.into(), temp_password: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditFilter {
    pub search: String,
    /// Mã người thực hiện; rỗng = tất cả; "SYSTEM" = hệ thống hoặc dòng lệnh
    pub user_id: String,
    pub entity: String,
    pub action: String,
    /// Ngày dạng YYYY-MM-DD (giờ Việt Nam); rỗng = không giới hạn
    pub from: String,
    pub to: String,
    /// Bắt đầu từ 1
    pub page: i64,
    pub page_size: i64,
}

impl Default for AuditFilter {
    fn default() -> Self {
        Self {
            search: String::new(),
            user_id: String::new(),
            entity: String::new(),
            action: String::new(),
            from: String::new(),
            to: String::new(),
            page: 1,
            page_size: DEFAULT_AUDIT_PAGE_SIZE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditItem {
    pub time: String,
    pub who: String,
    pub entity: String,
    pub action: String,
    pub summary: String,
    /// Nội dung trước và sau (JSON dạng chữ, đã cắt ngắn); rỗng nếu không có.
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditPage {
    pub items: Vec<AuditItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

impl AuditPage {
    pub fn total_pages(&self) -> i64 {
        ((self.total + self.page_size - 1) / self.page_size).max(1)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportLogItem {
    pub time: String,
    pub who: String,
    pub dataset: String,
    pub format: String,
    pub rows: i32,
    pub detail: String,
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
const DENIED: &str = "Chỉ quản trị viên được thực hiện thao tác này, hoặc phiên đăng nhập đã hết hạn.";

#[cfg(feature = "ssr")]
const SYSTEM_NAME: &str = "Hệ thống / dòng lệnh";

#[cfg(feature = "ssr")]
fn clip(text: String) -> String {
    const MAX: usize = 1500;
    if text.chars().count() > MAX {
        let mut cut: String = text.chars().take(MAX).collect();
        cut.push('…');
        cut
    } else {
        text
    }
}

#[cfg(feature = "ssr")]
fn parse_user_id(text: &str) -> Result<sqlx::types::Uuid, String> {
    text.trim()
        .parse::<sqlx::types::Uuid>()
        .map_err(|_| "Mã tài khoản không hợp lệ.".to_string())
}

#[cfg(feature = "ssr")]
enum AuditUser {
    Any,
    System,
    Id(sqlx::types::Uuid),
}

#[cfg(feature = "ssr")]
struct ParsedAudit {
    search: String,
    user: AuditUser,
    entity: Option<String>,
    action: Option<String>,
    from: Option<chrono::NaiveDate>,
    to: Option<chrono::NaiveDate>,
}

#[cfg(feature = "ssr")]
fn parse_date(text: &str) -> Result<Option<chrono::NaiveDate>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Ngày không hợp lệ.".to_string())
}

#[cfg(feature = "ssr")]
fn parse_audit_filter(f: &AuditFilter) -> Result<ParsedAudit, String> {
    let user = match f.user_id.trim() {
        "" => AuditUser::Any,
        "SYSTEM" => AuditUser::System,
        other => AuditUser::Id(parse_user_id(other)?),
    };
    let entity = match f.entity.trim() {
        "" => None,
        e if AUDIT_ENTITIES.contains(&e) => Some(e.to_string()),
        _ => return Err("Loại đối tượng không hợp lệ.".to_string()),
    };
    let action = match f.action.trim() {
        "" => None,
        a if AUDIT_ACTIONS.contains(&a) => Some(a.to_string()),
        _ => return Err("Hành động không hợp lệ.".to_string()),
    };
    let from = parse_date(&f.from)?;
    let to = parse_date(&f.to)?;
    if let (Some(a), Some(b)) = (from, to) {
        if a > b {
            return Err("Ngày bắt đầu phải trước hoặc bằng ngày kết thúc.".to_string());
        }
    }
    Ok(ParsedAudit {
        search: crate::server::import::text::clean(&f.search),
        user,
        entity,
        action,
        from,
        to,
    })
}

#[cfg(feature = "ssr")]
fn push_audit_filters(qb: &mut sqlx::QueryBuilder<'_, sqlx::Postgres>, p: &ParsedAudit) {
    qb.push(" WHERE true");
    match &p.user {
        AuditUser::Any => {}
        AuditUser::System => {
            qb.push(" AND h.user_id IS NULL");
        }
        AuditUser::Id(id) => {
            qb.push(" AND h.user_id = ").push_bind(*id);
        }
    }
    if let Some(entity) = &p.entity {
        qb.push(" AND h.entity_type = ").push_bind(entity.clone());
    }
    if let Some(action) = &p.action {
        qb.push(" AND h.action = ").push_bind(action.clone());
    }
    if let Some(from) = p.from {
        qb.push(" AND (h.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date >= ").push_bind(from);
    }
    if let Some(to) = p.to {
        qb.push(" AND (h.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date <= ").push_bind(to);
    }
    if !p.search.is_empty() {
        let pattern = format!("%{}%", crate::api::equipment::escape_like(&p.search));
        qb.push(" AND coalesce(h.summary, '') ILIKE ").push_bind(pattern);
    }
}

/// Danh sách mọi tài khoản. Chỉ Admin.
#[server]
pub async fn list_accounts() -> Result<Vec<AccountItem>, ServerFnError> {
    use sqlx::types::Uuid;

    use crate::api::auth::require_admin;
    use crate::server::auth::throttle;
    use crate::server::db;

    let me = require_admin().await?;
    let pool = db::pool();
    type Row = (Uuid, String, String, String, bool, bool, Option<String>, String);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, username, full_name, role, must_change_password, is_active, \
                to_char(last_login_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'DD/MM/YYYY HH24:MI'), \
                to_char(created_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'DD/MM/YYYY') \
         FROM users ORDER BY is_active DESC, username",
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    let locked = throttle::locked_usernames(pool).await.map_err(db_error)?;

    Ok(rows
        .into_iter()
        .map(
            |(id, username, full_name, role, must_change_password, is_active, last_login, created)| {
                let lock_minutes = locked
                    .get(&username)
                    .map(|secs| throttle::minutes_left(*secs))
                    .unwrap_or(0);
                AccountItem {
                    is_me: id == me.id,
                    id: id.to_string(),
                    username,
                    full_name,
                    role,
                    must_change_password,
                    is_active,
                    last_login: last_login.unwrap_or_default(),
                    created,
                    lock_minutes,
                }
            },
        )
        .collect())
}

/// Tạo tài khoản mới. Chỉ Admin. Mật khẩu tạm chỉ được trả về một lần này.
#[server]
pub async fn create_account(
    username: String,
    full_name: String,
    role: String,
) -> Result<AccountResult, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::api::validate::{check_full_name, check_username};
    use crate::server::auth::users::{create_user, Role, UserError};
    use crate::server::db;

    let Ok(admin) = require_admin().await else {
        return Ok(AccountResult::failure(DENIED));
    };
    let Some(role) = Role::parse(&role) else {
        return Ok(AccountResult::failure("Vai trò không hợp lệ."));
    };
    let username = username.trim().to_lowercase();
    if let Err(m) = check_username(&username) {
        return Ok(AccountResult::failure(m));
    }
    if let Err(m) = check_full_name(&full_name) {
        return Ok(AccountResult::failure(m));
    }
    match create_user(db::pool(), Some(admin.id), &username, &full_name, role).await {
        Ok(temp_password) => Ok(AccountResult {
            ok: true,
            message: format!("Đã tạo tài khoản {username}"),
            temp_password,
        }),
        Err(UserError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(AccountResult::failure(e.to_string())),
    }
}

/// Sửa họ tên và vai trò. Chỉ Admin. Đổi vai trò thì người đó bị đăng xuất khỏi mọi thiết bị.
#[server]
pub async fn update_account(
    user_id: String,
    full_name: String,
    role: String,
) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::auth::admin;
    use crate::server::auth::users::UserError;
    use crate::server::db;

    let Ok(me) = require_admin().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let id = match parse_user_id(&user_id) {
        Ok(id) => id,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    match admin::update(db::pool(), me.id, id, &full_name, &role).await {
        Ok(username) => Ok(MutationResult {
            ok: true,
            message: format!("Đã cập nhật tài khoản {username}"),
            code: String::new(),
        }),
        Err(UserError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// Khóa hoặc mở khóa tài khoản. Chỉ Admin. Khóa thì người đó bị đăng xuất khỏi mọi thiết bị.
#[server]
pub async fn set_account_active(user_id: String, active: bool) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::auth::admin;
    use crate::server::auth::users::UserError;
    use crate::server::db;

    let Ok(me) = require_admin().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let id = match parse_user_id(&user_id) {
        Ok(id) => id,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    match admin::set_active(db::pool(), me.id, id, active).await {
        Ok(username) => Ok(MutationResult {
            ok: true,
            message: if active {
                format!("Đã mở khóa tài khoản {username}")
            } else {
                format!("Đã khóa tài khoản {username}")
            },
            code: String::new(),
        }),
        Err(UserError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// Đặt lại mật khẩu cho người khác. Chỉ Admin. Mật khẩu tạm chỉ được trả về một lần này.
#[server]
pub async fn reset_account_password(user_id: String) -> Result<AccountResult, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::auth::admin;
    use crate::server::auth::users::UserError;
    use crate::server::db;

    let Ok(me) = require_admin().await else {
        return Ok(AccountResult::failure(DENIED));
    };
    let id = match parse_user_id(&user_id) {
        Ok(id) => id,
        Err(m) => return Ok(AccountResult::failure(m)),
    };
    match admin::reset_password(db::pool(), me.id, id).await {
        Ok((username, temp_password)) => Ok(AccountResult {
            ok: true,
            message: format!("Đã đặt lại mật khẩu của {username}"),
            temp_password,
        }),
        Err(UserError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(AccountResult::failure(e.to_string())),
    }
}

/// Danh sách người thực hiện để lọc nhật ký (gồm cả tài khoản đã khóa). Chỉ Admin.
#[server]
pub async fn list_audit_actors() -> Result<Vec<AssigneeOption>, ServerFnError> {
    use sqlx::types::Uuid;

    use crate::api::auth::require_admin;
    use crate::server::db;

    require_admin().await?;
    let rows: Vec<(Uuid, String, String)> =
        sqlx::query_as("SELECT id, full_name, username FROM users ORDER BY full_name")
            .fetch_all(db::pool())
            .await
            .map_err(db_error)?;
    Ok(rows
        .into_iter()
        .map(|(id, full_name, username)| AssigneeOption {
            id: id.to_string(),
            label: format!("{full_name} ({username})"),
        })
        .collect())
}

/// Nhật ký thay đổi dữ liệu (ai, lúc nào, trước và sau). Chỉ Admin.
#[server]
pub async fn list_audit_log(filter: AuditFilter) -> Result<AuditPage, ServerFnError> {
    use sqlx::{Postgres, QueryBuilder};

    use crate::api::auth::require_admin;
    use crate::server::db;

    require_admin().await?;
    let pool = db::pool();
    let parsed = parse_audit_filter(&filter).map_err(ServerFnError::new)?;
    let page_size = filter.page_size.clamp(10, 100);

    let mut count_qb = QueryBuilder::<Postgres>::new("SELECT count(*) FROM maintenance_history h");
    push_audit_filters(&mut count_qb, &parsed);
    let total: i64 = count_qb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(db_error)?;

    let total_pages = ((total + page_size - 1) / page_size).max(1);
    let page = filter.page.clamp(1, total_pages);

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT to_char(h.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'DD/MM/YYYY HH24:MI:SS'), \
                u.full_name, h.entity_type, h.action, h.summary, h.before_data::text, h.after_data::text \
         FROM maintenance_history h LEFT JOIN users u ON u.id = h.user_id",
    );
    push_audit_filters(&mut qb, &parsed);
    qb.push(" ORDER BY h.created_at DESC, h.id LIMIT ").push_bind(page_size);
    qb.push(" OFFSET ").push_bind((page - 1) * page_size);

    type Row = (String, Option<String>, String, String, Option<String>, Option<String>, Option<String>);
    let rows: Vec<Row> = qb
        .build_query_as::<Row>()
        .fetch_all(pool)
        .await
        .map_err(db_error)?;

    let items = rows
        .into_iter()
        .map(|(time, who, entity, action, summary, before, after)| AuditItem {
            time,
            who: who.unwrap_or_else(|| SYSTEM_NAME.to_string()),
            entity,
            action,
            summary: summary.unwrap_or_default(),
            before: clip(before.unwrap_or_default()),
            after: clip(after.unwrap_or_default()),
        })
        .collect();

    Ok(AuditPage { items, total, page, page_size })
}

/// 100 lần tải dữ liệu gần nhất. Chỉ Admin.
#[server]
pub async fn list_export_log() -> Result<Vec<ExportLogItem>, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::db;
    use crate::server::export::audit::{dataset_label, params_label};

    require_admin().await?;
    type Row = (String, Option<String>, String, String, i32, String);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT to_char(l.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'DD/MM/YYYY HH24:MI:SS'), \
                u.full_name, l.dataset, l.format, l.row_count, l.params::text \
         FROM export_logs l LEFT JOIN users u ON u.id = l.user_id \
         ORDER BY l.created_at DESC LIMIT 100",
    )
    .fetch_all(db::pool())
    .await
    .map_err(db_error)?;

    Ok(rows
        .into_iter()
        .map(|(time, who, dataset, format, rows, params)| ExportLogItem {
            time,
            who: who.unwrap_or_else(|| SYSTEM_NAME.to_string()),
            dataset: dataset_label(&dataset),
            format: if format == "xlsx" { "Excel".to_string() } else { "CSV".to_string() },
            rows,
            detail: params_label(&params),
        })
        .collect())
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoginLogItem {
    pub time: String,
    /// Tên đăng nhập nếu tài khoản có thật; rỗng nếu tên được gõ không tồn tại
    /// (không hiện để tránh lộ mật khẩu bị gõ nhầm vào ô tên).
    pub account: String,
    pub full_name: String,
    pub ip: String,
    pub success: bool,
}

/// Mở khóa đăng nhập tạm thời (xóa các lần sai gần đây). Chỉ Admin.
#[server]
pub async fn unlock_account_login(user_id: String) -> Result<MutationResult, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::auth::admin;
    use crate::server::auth::users::UserError;
    use crate::server::db;

    let Ok(me) = require_admin().await else {
        return Ok(MutationResult::failure(DENIED));
    };
    let id = match parse_user_id(&user_id) {
        Ok(id) => id,
        Err(m) => return Ok(MutationResult::failure(m)),
    };
    match admin::unlock_login(db::pool(), me.id, id).await {
        Ok(username) => Ok(MutationResult {
            ok: true,
            message: format!("Đã mở khóa đăng nhập cho {username}"),
            code: String::new(),
        }),
        Err(UserError::Db(e)) => Err(db_error(e)),
        Err(e) => Ok(MutationResult::failure(e.to_string())),
    }
}

/// 100 lần thử đăng nhập gần nhất. Chỉ Admin.
#[server]
pub async fn list_login_log() -> Result<Vec<LoginLogItem>, ServerFnError> {
    use crate::api::auth::require_admin;
    use crate::server::db;

    require_admin().await?;
    type Row = (String, Option<String>, Option<String>, String, bool);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT to_char(a.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'DD/MM/YYYY HH24:MI:SS'), \
                u.username, u.full_name, a.ip, a.success \
         FROM login_attempts a LEFT JOIN users u ON u.username = a.username \
         ORDER BY a.created_at DESC, a.id DESC LIMIT 100",
    )
    .fetch_all(db::pool())
    .await
    .map_err(db_error)?;

    Ok(rows
        .into_iter()
        .map(|(time, account, full_name, ip, success)| LoginLogItem {
            time,
            account: account.unwrap_or_default(),
            full_name: full_name.unwrap_or_default(),
            ip,
            success,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_cover_every_known_value() {
        for role in ROLES {
            assert_ne!(role_label(role), "Không rõ", "{role}");
        }
        for entity in AUDIT_ENTITIES {
            assert_ne!(entity_label(entity), "Khác", "{entity}");
        }
        for action in AUDIT_ACTIONS {
            assert_ne!(action_label(action), "Khác", "{action}");
        }
        assert_eq!(role_label("ADMIN"), "Quản trị viên");
        assert_eq!(role_label("lạ"), "Không rõ");
    }

    #[test]
    fn badges_differ_by_role_and_action() {
        assert_ne!(role_badge_class("ADMIN"), role_badge_class("EDITOR"));
        assert_ne!(role_badge_class("EDITOR"), role_badge_class("VIEWER"));
        assert_ne!(action_badge_class("CREATE"), action_badge_class("DELETE"));
    }

    #[test]
    fn audit_page_count() {
        let page = AuditPage { items: vec![], total: 120, page: 1, page_size: 50 };
        assert_eq!(page.total_pages(), 3);
        let empty = AuditPage { items: vec![], total: 0, page: 1, page_size: 50 };
        assert_eq!(empty.total_pages(), 1);
    }

    #[test]
    fn failure_results_carry_no_password() {
        let r = AccountResult::failure("lỗi");
        assert!(!r.ok);
        assert!(r.temp_password.is_empty());
    }

    #[cfg(feature = "ssr")]
    #[test]
    fn audit_filter_is_validated() {
        let ok = parse_audit_filter(&AuditFilter {
            entity: "user".into(),
            action: "UPDATE".into(),
            from: "2026-10-01".into(),
            to: "2026-10-31".into(),
            user_id: "SYSTEM".into(),
            ..Default::default()
        });
        assert!(ok.is_ok());

        let bad = |f: AuditFilter| parse_audit_filter(&f).is_err();
        assert!(bad(AuditFilter { entity: "bang_la".into(), ..Default::default() }));
        assert!(bad(AuditFilter { action: "XOA_HET".into(), ..Default::default() }));
        assert!(bad(AuditFilter { from: "01/10/2026".into(), ..Default::default() }));
        assert!(bad(AuditFilter { user_id: "không-phải-uuid".into(), ..Default::default() }));
        // Ngày bắt đầu sau ngày kết thúc
        assert!(bad(AuditFilter {
            from: "2026-11-01".into(),
            to: "2026-10-01".into(),
            ..Default::default()
        }));
    }

    #[cfg(feature = "ssr")]
    #[test]
    fn long_json_is_clipped() {
        assert_eq!(clip("ngắn".to_string()), "ngắn");
        let clipped = clip("x".repeat(3000));
        assert_eq!(clipped.chars().count(), 1501);
        assert!(clipped.ends_with('…'));
    }
}