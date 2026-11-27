//! Small formatting helpers shared by UI pages.

/// Format a Unix timestamp in milliseconds as `YYYY-MM-DD HH:MM UTC`.
///
/// Deliberately dependency-free: launch history only needs a stable, readable
/// stamp, and the conversion is pure integer math (Howard Hinnant's civil-date
/// algorithm).
pub fn fmt_ms(ms: i64) -> String {
    let secs = (ms / 1000).max(0);
    let days = secs / 86400;
    let time_of_day = secs % 86400;
    let hh = time_of_day / 3600;
    let mm = (time_of_day % 3600) / 60;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::fmt_ms;

    #[test]
    fn formats_epoch() {
        assert_eq!(fmt_ms(0), "1970-01-01 00:00 UTC");
    }

    #[test]
    fn formats_known_timestamp() {
        // 2021-11-22 21:29:00 UTC
        assert_eq!(fmt_ms(1_637_616_540_000), "2021-11-22 21:29 UTC");
    }

    #[test]
    fn clamps_negative_timestamps() {
        assert_eq!(fmt_ms(-1), "1970-01-01 00:00 UTC");
    }
}
