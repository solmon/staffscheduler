//! Cell text conventions (spec 05): `;`-separated lists, `SKILL:level`, `|` for any-groups.

use chrono::{Duration, NaiveDate, NaiveTime};
use scheduler_core::{Day, SkillLevel};

pub fn list(s: &str) -> Vec<String> {
    s.split(';')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(String::from)
        .collect()
}

pub fn join<S: AsRef<str>>(v: &[S]) -> String {
    v.iter().map(|s| s.as_ref()).collect::<Vec<_>>().join(";")
}

pub fn skill(s: &str) -> Result<SkillLevel, String> {
    let (code, level) = s
        .split_once(':')
        .ok_or_else(|| format!("`{s}` should look like SKILL:level"))?;
    let level: u8 = level
        .trim()
        .parse()
        .map_err(|_| format!("`{s}`: level must be a number"))?;
    Ok(SkillLevel {
        skill: code.trim().to_string(),
        level,
    })
}

pub fn skills(s: &str) -> Result<Vec<SkillLevel>, String> {
    list(s).iter().map(|x| skill(x)).collect()
}

pub fn skills_text(v: &[SkillLevel]) -> String {
    v.iter()
        .map(|s| format!("{}:{}", s.skill, s.level))
        .collect::<Vec<_>>()
        .join(";")
}

pub fn any_groups(s: &str) -> Result<Vec<Vec<SkillLevel>>, String> {
    list(s)
        .iter()
        .map(|g| g.split('|').map(|x| skill(x.trim())).collect())
        .collect()
}

pub fn any_groups_text(v: &[Vec<SkillLevel>]) -> String {
    v.iter()
        .map(|g| {
            g.iter()
                .map(|s| format!("{}:{}", s.skill, s.level))
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect::<Vec<_>>()
        .join(";")
}

pub fn day(s: &str) -> Result<Day, String> {
    let k = s.trim().to_ascii_lowercase();
    Day::ALL
        .into_iter()
        .find(|d| format!("{d:?}").to_ascii_lowercase() == k[..k.len().min(3)])
        .ok_or_else(|| format!("`{s}` is not a weekday (Mon…Sun)"))
}

pub fn days(s: &str) -> Result<Vec<Day>, String> {
    if s.trim().eq_ignore_ascii_case("all") || s.trim().eq_ignore_ascii_case("daily") {
        return Ok(Day::ALL.to_vec());
    }
    list(s).iter().map(|x| day(x)).collect()
}

pub fn days_text(v: &[Day]) -> String {
    v.iter()
        .map(|d| format!("{d:?}"))
        .collect::<Vec<_>>()
        .join(";")
}

pub fn boolean(s: &str, default: bool) -> Result<bool, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "" => Ok(default),
        "true" | "yes" | "y" | "1" => Ok(true),
        "false" | "no" | "n" | "0" => Ok(false),
        _ => Err(format!("`{s}` should be TRUE or FALSE")),
    }
}

/// ISO date or Excel serial number.
pub fn date(s: &str) -> Result<NaiveDate, String> {
    let t = s.trim();
    if let Ok(d) = NaiveDate::parse_from_str(&t[..t.len().min(10)], "%Y-%m-%d") {
        return Ok(d);
    }
    if let Ok(serial) = t.parse::<f64>() {
        if (1.0..2_958_466.0).contains(&serial) {
            return Ok(NaiveDate::from_ymd_opt(1899, 12, 30).expect("valid")
                + Duration::days(serial.floor() as i64));
        }
    }
    Err(format!("`{s}` is not a date (YYYY-MM-DD)"))
}

pub fn opt_date(s: &str) -> Result<Option<NaiveDate>, String> {
    if s.trim().is_empty() {
        Ok(None)
    } else {
        date(s).map(Some)
    }
}

/// `HH:MM` or an Excel time fraction.
pub fn time(s: &str) -> Result<NaiveTime, String> {
    let t = s.trim();
    if let Ok(x) = NaiveTime::parse_from_str(t, "%H:%M") {
        return Ok(x);
    }
    if let Ok(x) = NaiveTime::parse_from_str(t, "%H:%M:%S") {
        return Ok(x);
    }
    if let Ok(f) = t.parse::<f64>() {
        if (0.0..1.0).contains(&f) {
            let secs = (f * 86_400.0).round() as u32;
            return NaiveTime::from_num_seconds_from_midnight_opt(secs, 0)
                .ok_or_else(|| format!("`{s}` is not a time"));
        }
    }
    Err(format!("`{s}` is not a time (HH:MM)"))
}

pub fn num<T: std::str::FromStr>(s: &str, what: &str) -> Result<T, String> {
    s.trim()
        .parse()
        .map_err(|_| format!("{what} `{s}` is not a valid number"))
}
