use chrono::{Datelike, Duration, NaiveDate, Weekday};

use crate::api::monthly::{DayCell, WeekDto};

#[derive(Clone, Debug, PartialEq)]
pub struct WeekInfo {
    /// Số tuần ISO (1..=53).
    pub week: i16,
    /// Thứ Hai đầu tuần.
    pub start: NaiveDate,
    /// Chủ nhật cuối tuần.
    pub end: NaiveDate,
}

/// Các tuần ISO thuộc một tháng: tuần nào có ngày THỨ NĂM nằm trong tháng đó.
/// Nhờ vậy mỗi tuần thuộc đúng một tháng, và năm ISO của tuần luôn bằng năm của tháng.
pub fn weeks_of_month(year: i32, month: u32) -> Vec<WeekInfo> {
    let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let mut weeks = Vec::new();
    let mut day = first;
    while day.month() == month {
        if day.weekday() == Weekday::Thu {
            let start = day - Duration::days(3);
            weeks.push(WeekInfo {
                week: day.iso_week().week() as i16,
                start,
                end: start + Duration::days(6),
            });
        }
        match day.succ_opt() {
            Some(next) => day = next,
            None => break,
        }
    }
    weeks
}

/// Chuyển sang dạng gửi xuống trình duyệt: khoảng ngày và 7 ô ngày (đánh dấu ngày ngoài tháng).
pub fn week_dto(w: &WeekInfo, month: u32) -> WeekDto {
    let mut days = Vec::with_capacity(7);
    let mut d = w.start;
    for _ in 0..7 {
        days.push(DayCell { day: d.day(), in_month: d.month() == month });
        d = d + Duration::days(1);
    }
    WeekDto {
        week: w.week,
        range: format!("{} – {}", w.start.format("%d/%m"), w.end.format("%d/%m")),
        days,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn numbers(year: i32, month: u32) -> Vec<i16> {
        weeks_of_month(year, month).iter().map(|w| w.week).collect()
    }

    #[test]
    fn october_2026_has_weeks_40_to_44() {
        let w = weeks_of_month(2026, 10);
        assert_eq!(numbers(2026, 10), vec![40, 41, 42, 43, 44]);
        assert_eq!(w[0].start, date(2026, 9, 28)); // tuần 40 bắt đầu từ cuối tháng 9
        assert_eq!(w[4].end, date(2026, 11, 1)); // tuần 44 kết thúc ngày 1/11
    }

    #[test]
    fn december_2026_includes_week_53() {
        let w = weeks_of_month(2026, 12);
        assert_eq!(numbers(2026, 12), vec![49, 50, 51, 52, 53]);
        assert_eq!(w[4].end, date(2027, 1, 3));
    }

    #[test]
    fn january_2027_starts_with_week_1() {
        let w = weeks_of_month(2027, 1);
        assert_eq!(numbers(2027, 1), vec![1, 2, 3, 4]);
        assert_eq!(w[0].start, date(2027, 1, 4));
    }

    #[test]
    fn every_week_belongs_to_exactly_one_month() {
        // Số tuần ISO của năm: 2026 có 53 tuần, 2027 và 2028 có 52 tuần
        for (year, expected) in [(2026, 53), (2027, 52), (2028, 52)] {
            let mut all: Vec<i16> = (1..=12).flat_map(|m| numbers(year, m)).collect();
            assert_eq!(all.len(), expected, "năm {year}");
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), expected, "năm {year} có tuần bị tính hai lần");
        }
        assert!(weeks_of_month(2026, 13).is_empty());
    }

    #[test]
    fn week_dto_marks_days_outside_month() {
        let dto = week_dto(&weeks_of_month(2026, 10)[0], 10);
        assert_eq!(dto.week, 40);
        assert_eq!(dto.range, "28/09 – 04/10");
        assert_eq!((dto.days[0].day, dto.days[0].in_month), (28, false));
        assert_eq!((dto.days[3].day, dto.days[3].in_month), (1, true));
        assert_eq!(dto.days.len(), 7);
    }
}