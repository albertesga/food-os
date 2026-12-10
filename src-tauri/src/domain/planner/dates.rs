//! Días de calendario `YYYY-MM-DD` (fecha local, CLAUDE.md). Aritmética civil proleptica gregoriana
//! sin dependencias (algoritmo «days from civil» de H. Hinnant, dominio público).
use crate::error::{AppError, AppResult};

/// Rango admitido: suficiente para planificar y evita desbordes.
const MIN_YEAR: i64 = 2000;
const MAX_YEAR: i64 = 2200;

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

/// Días desde 1970-01-01.
pub fn parse(field: &str, s: &str) -> AppResult<i64> {
    let err = || AppError::validation(field, "Fecha no válida (AAAA-MM-DD).");
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(err());
    }
    let num =
        |r: std::ops::Range<usize>| -> AppResult<i64> { s[r].parse::<i64>().map_err(|_| err()) };
    if !s
        .bytes()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return Err(err());
    }
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    if !(MIN_YEAR..=MAX_YEAR).contains(&y)
        || !(1..=12).contains(&m)
        || d < 1
        || d > days_in_month(y, m)
    {
        return Err(err());
    }
    Ok(days_from_civil(y, m, d))
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn format(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// 0 = lunes … 6 = domingo (ISO 8601).
pub fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7)
}

/// Lunes de la semana de `days`.
pub fn week_start(days: i64) -> i64 {
    days - weekday(days)
}

pub fn add(date: &str, n: i64) -> AppResult<String> {
    Ok(format(parse("date", date)? + n))
}

/// Fechas de `from` a `to`, ambas incluidas. Máximo `max` días.
pub fn range(from: &str, to: &str, max: i64) -> AppResult<Vec<String>> {
    let (a, b) = (parse("from", from)?, parse("to", to)?);
    if b < a {
        return Err(AppError::validation(
            "to",
            "El final es anterior al inicio.",
        ));
    }
    if b - a + 1 > max {
        return Err(AppError::validation(
            "to",
            format!("Máximo {max} días por consulta."),
        ));
    }
    Ok((a..=b).map(format).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        for s in [
            "2000-01-01",
            "2024-02-29",
            "2026-12-10",
            "2026-12-31",
            "2100-03-01",
        ] {
            assert_eq!(format(parse("d", s).unwrap()), s);
        }
        assert!(parse("d", "1970-01-01").is_err()); // fuera de rango admitido
    }

    #[test]
    fn invalidas() {
        for s in [
            "2026-02-29",
            "2026-13-01",
            "2026-1-01",
            "2026/01/01",
            "abcd-ef-gh",
            "2026-00-10",
        ] {
            assert!(parse("d", s).is_err(), "{s}");
        }
    }

    #[test]
    fn dia_de_la_semana() {
        // 2026-12-14 es lunes; 2026-12-10, jueves.
        assert_eq!(weekday(parse("d", "2026-12-14").unwrap()), 0);
        assert_eq!(weekday(parse("d", "2026-12-10").unwrap()), 3);
        assert_eq!(
            format(week_start(parse("d", "2026-12-10").unwrap())),
            "2026-12-07"
        );
        assert_eq!(add("2026-12-31", 1).unwrap(), "2027-01-01");
    }

    #[test]
    fn rango() {
        assert_eq!(range("2026-12-30", "2027-01-02", 7).unwrap().len(), 4);
        assert!(range("2026-12-30", "2026-12-01", 7).is_err());
        assert!(range("2026-12-01", "2026-12-31", 7).is_err());
    }
}
