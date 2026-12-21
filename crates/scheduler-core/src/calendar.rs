//! Expands shift templates into time-zone-aware shift instances (FR-DOM-020).
//!
//! Instants are minutes since the Unix epoch (UTC). Real durations come from the instants, so a
//! 12-hour night shift is 11 or 13 hours across a DST change.

use crate::model::{Dataset, Day, Period, ShiftId};
use chrono::{NaiveDate, TimeZone};
use chrono_tz::Tz;

model! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShiftInstance {
        pub id: ShiftId,
        pub template: String,
        /// Local calendar date the shift starts on.
        #[cfg_attr(feature = "wasm", tsify(type = "string"))]
        pub date: NaiveDate,
        /// UTC minutes since epoch.
        pub start: i64,
        pub end: i64,
        /// Paid minutes, adjusted by any DST change in real duration.
        pub paid_minutes: u32,
        pub tags: Vec<String>,
        pub weekend: bool,
        pub holiday: bool,
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CalendarError {
    #[error("unknown time zone `{0}`")]
    UnknownTimeZone(String),
}

impl ShiftInstance {
    pub fn real_minutes(&self) -> i64 {
        self.end - self.start
    }

    pub fn overlaps(&self, other: &ShiftInstance) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

/// Expand every template over the period, in the department's time zone, ordered by start time.
pub fn expand_shifts(data: &Dataset, period: &Period) -> Result<Vec<ShiftInstance>, CalendarError> {
    let tz: Tz = data
        .department
        .time_zone
        .parse()
        .map_err(|_| CalendarError::UnknownTimeZone(data.department.time_zone.clone()))?;
    let mut out = Vec::new();
    for date in period.days() {
        let day = Day::of(date);
        for t in data.templates.iter().filter(|t| t.days.contains(&day)) {
            let local = date.and_time(t.start);
            // Non-existent local times (spring-forward gap) shift to the next valid instant;
            // ambiguous ones (fall-back) take the earlier.
            let start = tz
                .from_local_datetime(&local)
                .earliest()
                .or_else(|| {
                    tz.from_local_datetime(&(local + chrono::Duration::hours(1)))
                        .earliest()
                })
                .expect("a valid local time exists within an hour of any gap");
            let nominal_end_local = local + chrono::Duration::minutes(t.duration_minutes as i64);
            let end = tz
                .from_local_datetime(&nominal_end_local)
                .latest()
                .or_else(|| {
                    tz.from_local_datetime(&(nominal_end_local + chrono::Duration::hours(1)))
                        .earliest()
                })
                .expect("a valid local time exists within an hour of any gap");
            let start_min = start.timestamp() / 60;
            let end_min = end.timestamp() / 60;
            let real = end_min - start_min;
            let paid = (t.paid_minutes as i64 + (real - t.duration_minutes as i64)).max(0) as u32;
            out.push(ShiftInstance {
                id: ShiftId(0),
                template: t.code.clone(),
                date,
                start: start_min,
                end: end_min,
                paid_minutes: paid,
                tags: t.tags.clone(),
                weekend: data.department.weekend_days.contains(&day),
                holiday: data.holidays.contains(&date),
            });
        }
    }
    out.sort_by(|a, b| (a.start, &a.template).cmp(&(b.start, &b.template)));
    for (i, s) in out.iter_mut().enumerate() {
        s.id = ShiftId(i as u32);
    }
    Ok(out)
}

/// Local date helper for tests and callers.
pub fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Department, ShiftTemplate};
    use chrono::NaiveTime;

    fn night(tz: &str) -> Dataset {
        Dataset {
            department: Department {
                time_zone: tz.into(),
                ..Default::default()
            },
            templates: vec![ShiftTemplate {
                code: "N12".into(),
                name: "Night".into(),
                start: NaiveTime::from_hms_opt(19, 0, 0).unwrap(),
                duration_minutes: 720,
                paid_minutes: 690,
                days: Day::ALL.to_vec(),
                tags: vec!["Night".into()],
            }],
            ..Default::default()
        }
    }

    /// Verifies FR-DOM-020: night shifts are 13 h on fall-back and 11 h on spring-forward.
    #[test]
    fn dst_changes_real_duration() {
        let data = night("America/New_York");
        let fall = expand_shifts(
            &data,
            &Period {
                start: date(2027, 11, 6),
                end: date(2027, 11, 6),
            },
        )
        .unwrap();
        assert_eq!(fall[0].real_minutes(), 13 * 60);
        assert_eq!(fall[0].paid_minutes, 690 + 60);
        let spring = expand_shifts(
            &data,
            &Period {
                start: date(2027, 3, 13),
                end: date(2027, 3, 13),
            },
        )
        .unwrap();
        assert_eq!(spring[0].real_minutes(), 11 * 60);
        let normal = expand_shifts(
            &data,
            &Period {
                start: date(2027, 1, 4),
                end: date(2027, 1, 4),
            },
        )
        .unwrap();
        assert_eq!(normal[0].real_minutes(), 12 * 60);
    }

    #[test]
    fn unknown_zone_errors_and_ids_are_sequential() {
        assert!(expand_shifts(
            &night("Mars/Base"),
            &Period {
                start: date(2027, 1, 1),
                end: date(2027, 1, 1)
            }
        )
        .is_err());
        let s = expand_shifts(
            &night("UTC"),
            &Period {
                start: date(2027, 1, 1),
                end: date(2027, 1, 7),
            },
        )
        .unwrap();
        assert_eq!(s.len(), 7);
        assert!(s.iter().enumerate().all(|(i, x)| x.id == ShiftId(i as u32)));
        assert!(s.iter().filter(|x| x.weekend).count() == 2);
    }
}
