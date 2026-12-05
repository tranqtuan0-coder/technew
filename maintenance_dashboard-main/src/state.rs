use leptos::prelude::*;

use crate::api::auth::CurrentUser;

/// Các năm hiển thị trong ô chọn năm. Sẽ lấy từ database ở phase sau.
pub const YEARS: [i32; 3] = [2026, 2027, 2028];

/// Kế hoạch năm trong file CSV là năm 2027.
pub const DEFAULT_YEAR: i32 = 2027;

/// Trạng thái toàn ứng dụng, chia sẻ qua context.
#[derive(Clone, Copy)]
pub struct AppState {
    pub year: RwSignal<i32>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            year: RwSignal::new(DEFAULT_YEAR),
        }
    }
}

/// Người dùng đang đăng nhập (tải một lần mỗi lần mở trang). `None` = chưa đăng nhập.
#[derive(Clone, Copy)]
pub struct UserContext(pub Resource<Result<Option<CurrentUser>, ServerFnError>>);