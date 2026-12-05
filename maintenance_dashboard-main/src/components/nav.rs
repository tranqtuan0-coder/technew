use super::icons::IconKind;

pub struct NavItem {
    pub label: &'static str,
    pub href: &'static str,
    pub icon: IconKind,
}

pub const NAV_ITEMS: [NavItem; 7] = [
    NavItem { label: "Tổng quan", href: "/dashboard", icon: IconKind::Dashboard },
    NavItem { label: "Quản lý thiết bị", href: "/equipment", icon: IconKind::Equipment },
    NavItem { label: "Kế hoạch năm", href: "/maintenance/annual", icon: IconKind::CalendarYear },
    NavItem { label: "Lịch tháng", href: "/maintenance/monthly", icon: IconKind::CalendarMonth },
    NavItem { label: "Lịch sử bảo trì", href: "/maintenance/history", icon: IconKind::History },
    NavItem { label: "Nhập / Xuất", href: "/import-export", icon: IconKind::ImportExport },
    NavItem { label: "Cài đặt", href: "/settings", icon: IconKind::Settings },
];

pub struct TabItem {
    pub label: &'static str,
    pub href: &'static str,
}

/// Các tab nổi ở đáy màn hình, chỉ hiện ở nhóm Bảo trì.
pub const MAINTENANCE_TABS: [TabItem; 3] = [
    TabItem { label: "Kế hoạch năm", href: "/maintenance/annual" },
    TabItem { label: "Lịch tháng", href: "/maintenance/monthly" },
    TabItem { label: "Lịch sử", href: "/maintenance/history" },
];

/// Mục nào đang được chọn: đúng đường dẫn, hoặc là trang con (ví dụ /equipment/ABC).
pub fn is_active(current: &str, href: &str) -> bool {
    current == href || current.starts_with(&format!("{href}/"))
}

pub fn is_maintenance(path: &str) -> bool {
    path.starts_with("/maintenance")
}

/// Chuỗi breadcrumb cho từng đường dẫn.
pub fn breadcrumb(path: &str) -> Vec<&'static str> {
    let path = path.trim_end_matches('/');
    if path.starts_with("/equipment/") {
        return vec!["Thiết bị", "Chi tiết"];
    }
    match path {
        "/dashboard" => vec!["Tổng quan"],
        "/equipment" => vec!["Thiết bị"],
        "/maintenance/annual" => vec!["Bảo trì", "Kế hoạch năm"],
        "/maintenance/monthly" => vec!["Bảo trì", "Lịch tháng"],
        "/maintenance/history" => vec!["Bảo trì", "Lịch sử"],
        "/import-export" => vec!["Nhập / Xuất dữ liệu"],
        "/settings" => vec!["Cài đặt"],
        _ => vec!["Không tìm thấy"],
    }
}