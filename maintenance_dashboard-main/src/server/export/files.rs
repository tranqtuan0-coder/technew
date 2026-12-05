use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, XlsxError};

use super::Table;

/// Chống chèn công thức khi mở CSV bằng Excel: ô văn bản bắt đầu bằng `= + - @` (hoặc ký tự điều khiển)
/// được thêm một dấu nháy đơn ở đầu để Excel coi là chữ, không chạy như công thức.
pub fn safe_csv_cell(text: &str) -> String {
    match text.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{text}"),
        _ => text.to_string(),
    }
}

/// CSV UTF-8 có BOM để Excel hiển thị đúng tiếng Việt.
pub fn to_csv(table: &Table) -> Result<Vec<u8>, String> {
    // Bộ ghi bắt đầu sau 3 byte BOM
    let mut writer = csv::WriterBuilder::new()
        .flexible(true) // dòng tiêu đề báo cáo có ít cột hơn bảng
        .from_writer(vec![0xEF, 0xBB, 0xBF]);
    let err = |e: csv::Error| format!("Không tạo được file CSV: {e}");

    for row in &table.preamble {
        writer
            .write_record(row.iter().map(|c| safe_csv_cell(c)))
            .map_err(err)?;
    }
    writer.write_record(&table.headers).map_err(err)?;
    for row in &table.rows {
        writer
            .write_record(row.iter().map(|c| safe_csv_cell(c)))
            .map_err(err)?;
    }
    writer
        .into_inner()
        .map_err(|e| format!("Không tạo được file CSV: {e}"))
}

fn xe(e: XlsxError) -> String {
    format!("Không tạo được file Excel: {e}")
}

/// Excel (.xlsx): tiêu đề tô nền đậm, cố định hàng tiêu đề, bộ lọc, độ rộng cột, ô tháng/tuần căn giữa.
/// Mọi ô văn bản được ghi tường minh là chữ (không bao giờ thành công thức).
pub fn to_xlsx(table: &Table) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name(&table.sheet_name).map_err(xe)?;

    let border = Color::RGB(0xCBD5E1);
    let title = Format::new().set_bold().set_font_size(14.0);
    let head_left = Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0xFFFFFF))
        .set_background_color(Color::RGB(0x1E293B))
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin)
        .set_border_color(border);
    let head_center = head_left.clone().set_align(FormatAlign::Center);
    let cell_left = Format::new().set_border(FormatBorder::Thin).set_border_color(border);
    let cell_center = cell_left.clone().set_align(FormatAlign::Center);

    let is_centered = |col: usize| table.centered_from.map(|from| col >= from).unwrap_or(false);

    let mut row: u32 = 0;
    for line in &table.preamble {
        for (c, text) in line.iter().enumerate() {
            sheet
                .write_string_with_format(row, c as u16, text, &title)
                .map_err(xe)?;
        }
        row += 1;
    }

    let header_row = row;
    for (c, text) in table.headers.iter().enumerate() {
        let format = if is_centered(c) { &head_center } else { &head_left };
        sheet
            .write_string_with_format(row, c as u16, text, format)
            .map_err(xe)?;
    }
    sheet.set_row_height(header_row, 24.0).map_err(xe)?;
    row += 1;

    for line in &table.rows {
        for (c, text) in line.iter().enumerate() {
            let format = if is_centered(c) { &cell_center } else { &cell_left };
            if text.is_empty() {
                sheet.write_blank(row, c as u16, format).map_err(xe)?;
            } else {
                sheet
                    .write_string_with_format(row, c as u16, text, format)
                    .map_err(xe)?;
            }
        }
        row += 1;
    }

    for (c, width) in table.widths.iter().enumerate() {
        sheet.set_column_width(c as u16, *width).map_err(xe)?;
    }
    sheet.set_freeze_panes(header_row + 1, 0).map_err(xe)?;
    if !table.rows.is_empty() && !table.headers.is_empty() {
        let last_row = header_row + table.rows.len() as u32;
        let last_col = (table.headers.len() - 1) as u16;
        sheet.autofilter(header_row, 0, last_row, last_col).map_err(xe)?;
    }

    workbook.save_to_buffer().map_err(xe)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Table {
        Table {
            sheet_name: "Thiết bị".to_string(),
            preamble: vec![vec!["Tiêu đề".to_string()]],
            headers: vec!["ID".into(), "TÊN".into(), "T1".into()],
            rows: vec![
                vec!["A1".into(), "Dàn lạnh, \"Daikin\"".into(), "X".into()],
                vec!["=1+1".into(), "-5".into(), String::new()],
            ],
            widths: vec![10.0, 30.0, 5.0],
            centered_from: Some(2),
        }
    }

    #[test]
    fn csv_cell_safety() {
        assert_eq!(safe_csv_cell("=A1"), "'=A1");
        assert_eq!(safe_csv_cell("+1"), "'+1");
        assert_eq!(safe_csv_cell("@x"), "'@x");
        assert_eq!(safe_csv_cell("-5"), "'-5");
        assert_eq!(safe_csv_cell("a-b"), "a-b");
        assert_eq!(safe_csv_cell("Dàn lạnh"), "Dàn lạnh");
        assert_eq!(safe_csv_cell(""), "");
    }

    #[test]
    fn csv_has_bom_quotes_and_neutralizes_formulas() {
        let bytes = to_csv(&sample()).unwrap();
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]); // BOM UTF-8
        let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
        assert!(text.contains("\"Dàn lạnh, \"\"Daikin\"\"\"")); // dấu phẩy và nháy kép được bao đúng
        assert!(text.contains("'=1+1"));
        assert!(text.contains("'-5"));
        assert_eq!(text.lines().count(), 4); // tiêu đề báo cáo, tiêu đề cột, 2 dòng dữ liệu
    }

    #[test]
    fn xlsx_is_a_valid_zip_archive() {
        let bytes = to_xlsx(&sample()).unwrap();
        assert!(bytes.len() > 1000);
        assert_eq!(&bytes[..2], b"PK"); // .xlsx thực chất là file zip
    }

    #[test]
    fn xlsx_handles_empty_table_and_formula_like_text() {
        let mut table = sample();
        table.rows.clear();
        assert!(to_xlsx(&table).is_ok());
        // Chuỗi giống công thức vẫn là chữ thuần
        assert!(to_xlsx(&sample()).is_ok());
    }
}