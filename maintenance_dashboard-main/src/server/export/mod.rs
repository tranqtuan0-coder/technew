pub mod audit;
pub mod data;
pub mod files;
pub mod http;

/// Bảng dữ liệu sẵn sàng ghi ra CSV hoặc Excel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// Tên sheet trong file Excel (tối đa 31 ký tự, không chứa `[ ] : * ? / \`).
    pub sheet_name: String,
    /// Các dòng đặt trước dòng tiêu đề cột (tiêu đề báo cáo, năm...).
    pub preamble: Vec<Vec<String>>,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Độ rộng từng cột trong Excel (đơn vị: ký tự).
    pub widths: Vec<f64>,
    /// Các cột từ vị trí này trở đi được căn giữa (cột tháng, cột tuần).
    pub centered_from: Option<usize>,
}