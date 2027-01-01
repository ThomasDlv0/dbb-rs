//! Les dates, à partir du nombre de millisecondes gardé avec les fiches.

/// Année, mois, jour, heure, minute et seconde, en temps universel.
pub fn calendar(ms: i64) -> (i64, u8, u8, u8, u8, u8) {
    let seconds = ms.div_euclid(1_000);
    let (days, time) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Calendrier compté à partir du 1er mars de l'an 0 : le 29 février y est le dernier jour de
    // l'année (méthode de Howard Hinnant).
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (
        year,
        month as u8,
        day as u8,
        (time / 3_600) as u8,
        (time / 60 % 60) as u8,
        (time % 60) as u8,
    )
}

/// Une date comme `2027-01-01T09:34:56Z`.
pub fn iso_date(ms: i64) -> String {
    let (year, month, day, hour, minute, second) = calendar(ms);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// L'inverse de [`iso_date`]. L'heure peut manquer.
pub fn parse_date(text: &str) -> Option<i64> {
    let text = text.trim().trim_end_matches('Z');
    let (date, time) = text.split_once(['T', ' ']).unwrap_or((text, "00:00:00"));
    let numbers = |text: &str, separator: char| -> Option<[i64; 3]> {
        let part = |part: &str| part.parse::<u16>().ok().map(i64::from);
        let parts: Option<Vec<i64>> = text.split(separator).map(part).collect();
        parts?.try_into().ok()
    };
    let ([year, month, day], [hour, minute, second]) = (numbers(date, '-')?, numbers(time, ':')?);
    let days = {
        // Comme dans [`calendar`] : l'année commence en mars.
        let year = if month <= 2 { year - 1 } else { year };
        let month = if month > 2 { month - 3 } else { month + 9 };
        let (era, year_of_era) = (year.div_euclid(400), year.rem_euclid(400));
        let day_of_year = (153 * month + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    };
    let ms = (days * 86_400 + hour * 3_600 + minute * 60 + second) * 1_000;
    // Un 31 février ou une 25e heure donnent une autre date que celle qui est écrite.
    let written = (year, month, day, hour, minute, second);
    let (y, mo, d, h, mi, s) = calendar(ms);
    let read = (y, mo.into(), d.into(), h.into(), mi.into(), s.into());
    (written == read).then_some(ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_follow_the_calendar() {
        for (ms, expected) in [
            (951_782_400_000, "2000-02-29T00:00:00Z"),
            (1_709_251_199_000, "2024-02-29T23:59:59Z"),
            (1_735_689_600_000, "2025-01-01T00:00:00Z"),
            (-1_000, "1969-12-31T23:59:59Z"),
        ] {
            assert_eq!(iso_date(ms), expected);
            assert_eq!(parse_date(expected), Some(ms));
        }
    }

    #[test]
    fn a_date_is_read_back_or_refused() {
        // Tous les jours de quatre siècles, et un peu plus.
        for day in -150_000..30_000 {
            let ms = day * 86_400_000 + 45_296_000;
            assert_eq!(parse_date(&iso_date(ms)), Some(ms));
        }
        assert_eq!(parse_date("2027-01-01"), Some(1_798_761_600_000));
        assert_eq!(parse_date(" 2027-01-01 09:34:56 "), Some(1_798_796_096_000));
        for wrong in [
            "",
            "hier",
            "2027-02-31",
            "2027-13-01",
            "2027-01-01T25:00:00Z",
            "2027-01",
            "1/2/2027",
            "99999999999999-01-01",
        ] {
            assert_eq!(parse_date(wrong), None, "{wrong}");
        }
    }
}
