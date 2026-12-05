use axum::extract::Query;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

use super::data::{self, ExportError};
use super::{audit, files, Table};
use crate::api::export::ExportParams;
use crate::server::auth::{http as auth_http, session};
use crate::server::db;

#[derive(Clone, Copy)]
enum Dataset {
    Equipment,
    Annual,
    Monthly,
    Executions,
}
impl Dataset {
    /// Mã bộ dữ liệu (khớp với `DATASETS` và bảng export_logs).
    fn code(self) -> &'static str {
        match self {
            Dataset::Equipment => "equipment",
            Dataset::Annual => "annual",
            Dataset::Monthly => "monthly",
            Dataset::Executions => "executions",
        }
    }
}
pub async fn equipment(headers: HeaderMap, Query(p): Query<ExportParams>) -> Response {
    respond(headers, Dataset::Equipment, p).await
}

pub async fn annual(headers: HeaderMap, Query(p): Query<ExportParams>) -> Response {
    respond(headers, Dataset::Annual, p).await
}

pub async fn monthly(headers: HeaderMap, Query(p): Query<ExportParams>) -> Response {
    respond(headers, Dataset::Monthly, p).await
}

pub async fn executions(headers: HeaderMap, Query(p): Query<ExportParams>) -> Response {
    respond(headers, Dataset::Executions, p).await
}

fn text_error(status: StatusCode, message: &str) -> Response {
    let mut response = (status, message.to_string()).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

fn error_response(error: ExportError) -> Response {
    match error {
        ExportError::Invalid(message) => text_error(StatusCode::BAD_REQUEST, &message),
        ExportError::TooMany => text_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            &format!(
                "Có hơn {} dòng nên không xuất được trong một file. Hãy dùng bộ lọc để thu hẹp rồi thử lại.",
                data::MAX_ROWS
            ),
        ),
        ExportError::Db(e) => {
            eprintln!("Lỗi database khi xuất dữ liệu: {e}");
            text_error(StatusCode::INTERNAL_SERVER_ERROR, "Lỗi hệ thống, vui lòng thử lại sau.")
        }
    }
}

async fn build(
    pool: &sqlx::PgPool,
    dataset: Dataset,
    p: &ExportParams,
) -> Result<(Table, String), ExportError> {
    match dataset {
        Dataset::Equipment => Ok((data::equipment(pool, p).await?, "danh-sach-thiet-bi".to_string())),
        Dataset::Annual => Ok((
            data::annual(pool, p.year, p).await?,
            format!("ke-hoach-nam-{}", p.year),
        )),
        Dataset::Monthly => Ok((
            data::monthly(pool, p.year, p.month, p).await?,
            format!("lich-tuan-{}-{:02}", p.year, p.month),
        )),
        Dataset::Executions => {
            let table = data::executions(pool, p.year, p).await?;
            let name = if p.month > 0 {
                format!("thuc-hien-bao-tri-{}-{:02}", p.year, p.month)
            } else {
                format!("thuc-hien-bao-tri-{}", p.year)
            };
            Ok((table, name))
        }
    }
}

async fn respond(headers: HeaderMap, dataset: Dataset, p: ExportParams) -> Response {
    let pool = db::pool();

    // Lớp bảo vệ thứ hai: ngoài lớp đăng nhập chung của ứng dụng, tự kiểm tra phiên ở đây
    let user = match auth_http::session_token(&headers) {
        Some(token) => match session::lookup(pool, &token).await {
            Ok(Some(user)) if !user.must_change_password => user,
            Ok(_) => return text_error(StatusCode::UNAUTHORIZED, "Bạn cần đăng nhập để tải dữ liệu."),
            Err(e) => {
                eprintln!("Lỗi kiểm tra phiên đăng nhập: {e}");
                return text_error(StatusCode::INTERNAL_SERVER_ERROR, "Lỗi hệ thống, vui lòng thử lại sau.");
            }
        },
        None => return text_error(StatusCode::UNAUTHORIZED, "Bạn cần đăng nhập để tải dữ liệu."),
    };

    let xlsx = match p.format.as_str() {
        "csv" => false,
        "xlsx" => true,
        _ => return text_error(StatusCode::BAD_REQUEST, "Định dạng không hợp lệ (chọn csv hoặc xlsx)."),
    };

    let (table, base_name) = match build(pool, dataset, &p).await {
        Ok(result) => result,
        Err(e) => return error_response(e),
    };    
    // Ghi nhật ký TRƯỚC khi trả file: không ghi được nhật ký thì không cho tải
    if let Err(e) = audit::record(pool, user.id, dataset.code(), &p.format, table.rows.len(), &p).await {
        eprintln!("Không ghi được nhật ký tải dữ liệu: {e}");
        return text_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Không ghi được nhật ký tải dữ liệu, vui lòng thử lại.",
        );
    }

    eprintln!(
        "Xuất dữ liệu: {base_name} ({} dòng, {}) bởi {}",
        table.rows.len(),
        p.format,
        user.username
    );

    // Tạo file trên luồng riêng để không chặn các yêu cầu khác khi file lớn
    let built = tokio::task::spawn_blocking(move || {
        if xlsx {
            files::to_xlsx(&table)
        } else {
            files::to_csv(&table)
        }
    })
    .await;
    let bytes = match built {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(message)) => {
            eprintln!("{message}");
            return text_error(StatusCode::INTERNAL_SERVER_ERROR, "Không tạo được file, vui lòng thử lại.");
        }
        Err(e) => {
            eprintln!("Lỗi khi tạo file xuất: {e}");
            return text_error(StatusCode::INTERNAL_SERVER_ERROR, "Không tạo được file, vui lòng thử lại.");
        }
    };

    let (content_type, extension) = if xlsx {
        ("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "xlsx")
    } else {
        ("text/csv; charset=utf-8", "csv")
    };
    let disposition = format!("attachment; filename=\"{base_name}.{extension}\"");

    let mut response = Response::new(axum::body::Body::from(bytes));
    let h = response.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Ok(value) = HeaderValue::from_str(&disposition) {
        h.insert(header::CONTENT_DISPOSITION, value);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    response
}