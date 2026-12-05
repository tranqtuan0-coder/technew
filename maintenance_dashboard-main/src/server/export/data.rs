use chrono::NaiveDate;
use sqlx::{PgPool, Postgres, QueryBuilder};

use super::Table;
use crate::api::annual::{push_annual_filters, AnnualFilter};
use crate::api::equipment::{push_filters, sort_column, EquipmentFilter, FROM_CLAUSE};
use crate::api::execution::{push_exec_inner, status_label, STATUS_FILTERS};
use crate::api::export::ExportParams;
use crate::api::monthly::push_search_group;
use crate::server::weeks::weeks_of_month;

/// Số dòng tối đa mỗi file.
pub const MAX_ROWS: i64 = 20_000;

#[derive(Debug)]
pub enum ExportError {
    Invalid(String),
    TooMany,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for ExportError {
    fn from(e: sqlx::Error) -> Self {
        ExportError::Db(e)
    }
}

fn check_year(year: i32) -> Result<(), ExportError> {
    if (2000..=2100).contains(&year) {
        Ok(())
    } else {
        Err(ExportError::Invalid("Năm không hợp lệ.".to_string()))
    }
}

fn check_size(len: usize) -> Result<(), ExportError> {
    if len as i64 > MAX_ROWS {
        Err(ExportError::TooMany)
    } else {
        Ok(())
    }
}

fn dmy(date: NaiveDate) -> String {
    date.format("%d/%m/%Y").to_string()
}

fn text(value: Option<String>) -> String {
    value.unwrap_or_default()
}

fn headers(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Danh sách thiết bị theo đúng bộ lọc và thứ tự sắp xếp của trang Quản lý thiết bị.
pub async fn equipment(pool: &PgPool, p: &ExportParams) -> Result<Table, ExportError> {
    let filter = EquipmentFilter {
        search: p.search.clone(),
        group: p.group.clone(),
        location: p.location.clone(),
        frequency: p.frequency.clone(),
        sort: p.sort.clone(),
        desc: p.desc,
        ..Default::default()
    };

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT e.code, e.name, g.name, e.location, e.model_code, e.type_label, e.frequency_label",
    );
    qb.push(FROM_CLAUSE);
    push_filters(&mut qb, &filter);
    qb.push(" ORDER BY ").push(sort_column(&filter.sort));
    qb.push(if filter.desc { " DESC" } else { " ASC" });
    qb.push(", e.code ASC LIMIT ").push_bind(MAX_ROWS + 1);

    type Row = (String, String, String, Option<String>, Option<String>, Option<String>, String);
    let rows: Vec<Row> = qb.build_query_as::<Row>().fetch_all(pool).await?;
    check_size(rows.len())?;

    Ok(Table {
        sheet_name: "Thiết bị".to_string(),
        preamble: Vec::new(),
        headers: headers(&[
            "ID THIẾT BỊ",
            "TÊN THIẾT BỊ",
            "NHÓM THIẾT BỊ",
            "VỊ TRÍ",
            "MÃ THIẾT BỊ",
            "LOẠI THIẾT BỊ",
            "TẦN SUẤT BẢO TRÌ",
        ]),
        rows: rows
            .into_iter()
            .map(|(code, name, group, location, model, kind, freq)| {
                vec![code, name, group, text(location), text(model), text(kind), freq]
            })
            .collect(),
        widths: vec![14.0, 48.0, 16.0, 30.0, 22.0, 18.0, 18.0],
        centered_from: None,
    })
}

/// Kế hoạch năm: chỉ các thiết bị CÓ kế hoạch ở năm đó. Cùng bố cục với file nhập nên có thể nhập lại.
pub async fn annual(pool: &PgPool, year: i32, p: &ExportParams) -> Result<Table, ExportError> {
    check_year(year)?;
    let filter = AnnualFilter {
        search: p.search.clone(),
        group: p.group.clone(),
        ..Default::default()
    };

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT e.code, e.name, e.frequency_label, g.name, e.location, e.model_code, e.type_label, \
                coalesce(array_agg(m.month ORDER BY m.month) FILTER (WHERE m.month IS NOT NULL), ARRAY[]::int2[]) \
         FROM equipment e \
         JOIN equipment_groups g ON g.id = e.group_id \
         LEFT JOIN maintenance_plans p ON p.equipment_id = e.id AND p.year = ",
    );
    qb.push_bind(year);
    qb.push(" LEFT JOIN plan_months m ON m.plan_id = p.id");
    push_annual_filters(&mut qb, &filter);
    qb.push(
        " AND p.id IS NOT NULL \
          GROUP BY e.id, e.code, e.name, e.frequency_label, g.name, e.location, e.model_code, e.type_label \
          ORDER BY e.code LIMIT ",
    );
    qb.push_bind(MAX_ROWS + 1);

    type Row = (String, String, String, String, Option<String>, Option<String>, Option<String>, Vec<i16>);
    let rows: Vec<Row> = qb.build_query_as::<Row>().fetch_all(pool).await?;
    check_size(rows.len())?;

    let mut head = headers(&[
        "ID THIẾT BỊ",
        "TÊN THIẾT BỊ",
        "TẦN SUẤT BẢO TRÌ",
        "NHÓM THIẾT BỊ",
        "VỊ TRÍ",
        "MÃ THIẾT BỊ",
        "LOẠI THIẾT BỊ",
    ]);
    for m in 1..=12 {
        head.push(format!("T{m}"));
    }

    let body = rows
        .into_iter()
        .map(|(code, name, freq, group, location, model, kind, months)| {
            let mut cells = vec![code, name, freq, group, text(location), text(model), text(kind)];
            for m in 1..=12i16 {
                cells.push(if months.contains(&m) { "X".to_string() } else { String::new() });
            }
            cells
        })
        .collect();

    let mut widths = vec![14.0, 48.0, 18.0, 16.0, 30.0, 22.0, 18.0];
    widths.extend(std::iter::repeat(5.5).take(12));

    Ok(Table {
        sheet_name: format!("Kế hoạch {year}"),
        // Hai dòng đầu giống file gốc: tiêu đề và ô "Năm" (để nhập lại tự nhận đúng năm)
        preamble: vec![
            vec![format!("KẾ HOẠCH BẢO TRÌ NĂM {year}")],
            vec!["Năm".to_string(), year.to_string()],
        ],
        headers: head,
        rows: body,
        widths,
        centered_from: Some(7),
    })
}

/// Lịch tuần của một tháng: các thiết bị có lịch trong các tuần ISO của tháng đó.
pub async fn monthly(pool: &PgPool, year: i32, month: i32, p: &ExportParams) -> Result<Table, ExportError> {
    check_year(year)?;
    if !(1..=12).contains(&month) {
        return Err(ExportError::Invalid("Tháng không hợp lệ.".to_string()));
    }
    let info = weeks_of_month(year, month as u32);
    let week_nums: Vec<i16> = info.iter().map(|w| w.week).collect();

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT e.code, g.name, e.name, max(s.form), e.frequency_label, array_agg(s.iso_week ORDER BY s.iso_week) \
         FROM maintenance_schedules s \
         JOIN equipment e ON e.id = s.equipment_id AND e.deleted_at IS NULL \
         JOIN equipment_groups g ON g.id = e.group_id \
         WHERE s.week_year = ",
    );
    qb.push_bind(year);
    qb.push(" AND s.iso_week = ANY(").push_bind(week_nums).push(")");
    push_search_group(&mut qb, &p.search, &p.group);
    qb.push(" GROUP BY e.id, e.code, g.name, e.name, e.frequency_label ORDER BY e.code LIMIT ")
        .push_bind(MAX_ROWS + 1);

    type Row = (String, String, String, Option<String>, String, Vec<i16>);
    let rows: Vec<Row> = qb.build_query_as::<Row>().fetch_all(pool).await?;
    check_size(rows.len())?;

    let mut head = headers(&["ID THIẾT BỊ", "NHÓM THIẾT BỊ", "TÊN THIẾT BỊ", "HÌNH THỨC", "TẦN SUẤT BẢO TRÌ"]);
    for w in &info {
        head.push(format!("TUẦN {}", w.week));
    }

    let body = rows
        .into_iter()
        .map(|(code, group, name, form, freq, weeks)| {
            let mut cells = vec![code, group, name, text(form), freq];
            for w in &info {
                cells.push(if weeks.contains(&w.week) { "X".to_string() } else { String::new() });
            }
            cells
        })
        .collect();

    let mut widths = vec![14.0, 16.0, 48.0, 14.0, 18.0];
    widths.extend(std::iter::repeat(10.0).take(info.len()));

    Ok(Table {
        sheet_name: format!("Lịch tuần {month:02}-{year}"),
        preamble: vec![vec![format!(
            "LỊCH BẢO TRÌ THÁNG {month}/{year} (tuần ISO 8601, tính vào tháng chứa ngày thứ Năm của tuần)"
        )]],
        headers: head,
        rows: body,
        widths,
        centered_from: Some(5),
    })
}

/// Thực hiện bảo trì: từng lịch tuần kèm trạng thái, theo đúng bộ lọc của trang Thực hiện bảo trì.
pub async fn executions(pool: &PgPool, year: i32, p: &ExportParams) -> Result<Table, ExportError> {
    check_year(year)?;
    if !(0..=12).contains(&p.month) {
        return Err(ExportError::Invalid("Tháng không hợp lệ.".to_string()));
    }
    if !p.status.is_empty() && !STATUS_FILTERS.contains(&p.status.as_str()) {
        return Err(ExportError::Invalid("Trạng thái không hợp lệ.".to_string()));
    }
    let week_nums: Option<Vec<i16>> = (p.month > 0).then(|| {
        weeks_of_month(year, p.month as u32)
            .iter()
            .map(|w| w.week)
            .collect()
    });

    let mut qb = QueryBuilder::<Postgres>::new(
        "SELECT t.code, t.name, t.group_name, t.week_year, t.iso_week, t.week_start, t.due_date, \
                t.display_status, t.actual_date, t.assignee_name, t.note \
         FROM (",
    );
    push_exec_inner(&mut qb, year, week_nums.as_deref(), &p.search, &p.group);
    qb.push(") t");
    if !p.status.is_empty() {
        qb.push(" WHERE t.display_status = ").push_bind(p.status.clone());
    }
    qb.push(" ORDER BY t.due_date, t.code LIMIT ").push_bind(MAX_ROWS + 1);

    type Row = (
        String,
        String,
        String,
        i32,
        i16,
        NaiveDate,
        NaiveDate,
        String,
        Option<NaiveDate>,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<Row> = qb.build_query_as::<Row>().fetch_all(pool).await?;
    check_size(rows.len())?;

    let body = rows
        .into_iter()
        .map(|(code, name, group, week_year, iso_week, start, due, status, actual, assignee, note)| {
            vec![
                code,
                name,
                group,
                format!("Tuần {iso_week}/{week_year}"),
                dmy(start),
                dmy(due),
                status_label(&status).to_string(),
                actual.map(dmy).unwrap_or_default(),
                text(assignee),
                text(note),
            ]
        })
        .collect();

    let scope = if p.month > 0 { format!("THÁNG {}/{year}", p.month) } else { format!("NĂM {year}") };
    Ok(Table {
        sheet_name: format!("Thực hiện {year}"),
        preamble: vec![vec![format!("THỰC HIỆN BẢO TRÌ {scope}")]],
        headers: headers(&[
            "ID THIẾT BỊ",
            "TÊN THIẾT BỊ",
            "NHÓM THIẾT BỊ",
            "LỊCH TUẦN",
            "TỪ NGÀY",
            "HẠN",
            "TRẠNG THÁI",
            "NGÀY THỰC TẾ",
            "NGƯỜI PHỤ TRÁCH",
            "GHI CHÚ",
        ]),
        rows: body,
        widths: vec![14.0, 44.0, 16.0, 16.0, 13.0, 13.0, 18.0, 15.0, 24.0, 40.0],
        centered_from: None,
    })
}