use chrono::{Local, NaiveDate, NaiveTime, SecondsFormat, TimeZone, Utc};
use serde::Deserialize;

/// Turns a range of days in the Mac's time zone into the UTC timestamps the database stores.
/// Both ends are inclusive.
pub fn local_day_bounds(from: &str, to: &str) -> (String, String) {
    let midnight = |day: NaiveDate| {
        let naive = day.and_time(NaiveTime::MIN);
        Local
            .from_local_datetime(&naive)
            .earliest()
            .map_or_else(|| Utc.from_utc_datetime(&naive), |t| t.with_timezone(&Utc))
    };
    let parse = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    let start = parse(from).map_or_else(
        || from.to_string(),
        |d| midnight(d).format("%Y-%m-%dT%H:%M:%S").to_string(),
    );
    let end = parse(to).and_then(|d| d.succ_opt()).map_or_else(
        || format!("{to}T23:59:59Z"),
        |d| {
            (midnight(d) - chrono::Duration::milliseconds(1))
                .to_rfc3339_opts(SecondsFormat::Millis, true)
        },
    );
    (start, end)
}

#[derive(Deserialize)]
pub struct DateRangeParams {
    pub from: Option<String>,
    pub to: Option<String>,
    pub agent: Option<String>,
    pub account: Option<String>,
}

impl DateRangeParams {
    /// Returns (from_date, to_date) with 30-day default window
    pub fn resolve(&self) -> (String, String) {
        let to = self.to.clone().unwrap_or_else(|| {
            chrono::Local::now().format("%Y-%m-%d").to_string()
        });
        let from = self.from.clone().unwrap_or_else(|| {
            (chrono::Local::now() - chrono::Duration::days(30))
                .format("%Y-%m-%d")
                .to_string()
        });
        (from, to)
    }
}

#[derive(Deserialize)]
pub struct PaginationParams {
    pub page: Option<u32>,
    pub limit: Option<u32>,
    pub sort: Option<String>,
    pub order: Option<String>,
}

impl PaginationParams {
    /// Returns (page, limit, sort, order) with defaults: page=1, limit=20, sort="date", order="desc"
    pub fn resolve(&self) -> (u32, u32, String, String) {
        let page = self.page.unwrap_or(1);
        let limit = self.limit.unwrap_or(20);
        let sort = self.sort.clone().unwrap_or_else(|| "date".to_string());
        let order = self.order.clone().unwrap_or_else(|| "desc".to_string());
        (page, limit, sort, order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_bounds_cover_the_local_day_only() {
        let (start, end) = local_day_bounds("2026-12-20", "2026-12-20");
        let utc = |h, m, s| {
            Local
                .with_ymd_and_hms(2026, 12, 20, h, m, s)
                .unwrap()
                .with_timezone(&Utc)
                .to_rfc3339_opts(SecondsFormat::Millis, true)
        };
        assert!(start <= utc(0, 0, 0) && utc(23, 59, 59) <= end);
        let before = Local.with_ymd_and_hms(2026, 12, 19, 23, 59, 59).unwrap();
        let after = Local.with_ymd_and_hms(2026, 12, 21, 0, 0, 0).unwrap();
        let iso = |t: chrono::DateTime<Local>| t.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Millis, true);
        assert!(iso(before) < start && iso(after) > end);
    }
}
