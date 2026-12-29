use chrono::{DateTime, Datelike, Local, LocalResult, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Seasonal look of the Milwy Fox mascot. The season is derived only from the
/// local calendar date of the operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Winter,
    Spring,
    Summer,
    Autumn,
}

impl Season {
    pub const ALL: [Season; 4] = [
        Season::Winter,
        Season::Spring,
        Season::Summer,
        Season::Autumn,
    ];

    pub fn from_date(date: NaiveDate) -> Self {
        match date.month() {
            12 | 1 | 2 => Season::Winter,
            3..=5 => Season::Spring,
            6..=8 => Season::Summer,
            _ => Season::Autumn,
        }
    }

    #[allow(dead_code)]
    pub fn from_local_now() -> Self {
        Self::from_date(Local::now().date_naive())
    }

    #[allow(dead_code)]
    pub fn slug(self) -> &'static str {
        match self {
            Season::Winter => "winter",
            Season::Spring => "spring",
            Season::Summer => "summer",
            Season::Autumn => "autumn",
        }
    }

    pub fn label_ru(self) -> &'static str {
        match self {
            Season::Winter => "Зима",
            Season::Spring => "Весна",
            Season::Summer => "Лето",
            Season::Autumn => "Осень",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Season::Winter => "Winter",
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
        }
    }

    pub fn label(self, ru: bool) -> &'static str {
        if ru {
            self.label_ru()
        } else {
            self.label_en()
        }
    }
}

/// How often the date is re-checked even without a midnight boundary. This is
/// cheap (one local date read per minute) and also catches timezone changes
/// made while the app stays open.
const POLL_INTERVAL: Duration = Duration::from_secs(60);

fn next_midnight_after(now: DateTime<Local>) -> Option<DateTime<Local>> {
    let tomorrow = now.date_naive().succ_opt()?;
    // One second after local midnight avoids races around the date boundary.
    let naive = tomorrow.and_hms_opt(0, 0, 1)?;
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(dt) => Some(dt),
        LocalResult::Ambiguous(a, b) => Some(a.min(b)),
        // Midnight may not exist on a DST transition day; fall back to the
        // regular poll interval instead of guessing.
        LocalResult::None => None,
    }
}

fn duration_until_next_midnight(now: DateTime<Local>) -> Duration {
    match next_midnight_after(now) {
        Some(next) => (next - now)
            .to_std()
            .unwrap_or_else(|_| Duration::from_secs(60))
            .max(Duration::from_secs(1)),
        None => POLL_INTERVAL,
    }
}

/// Tracks the active season and checks it efficiently: at startup, around the
/// next local midnight, once a minute (timezone changes), and on focus regain.
///
/// The owner-only DEV section may pin a season manually; the automatic date
/// clock keeps running underneath so clearing the override returns to the
/// correct calendar season immediately.
pub struct SeasonManager {
    /// Season computed from the local calendar date.
    auto: Season,
    /// Manual override set from the DEV section (owner account only).
    manual: Option<Season>,
    /// Effective season (`manual.unwrap_or(auto)`).
    current: Season,
    next_midnight: Instant,
    next_poll: Instant,
}

impl SeasonManager {
    pub fn new() -> Self {
        let now = Local::now();
        let auto = Season::from_date(now.date_naive());
        let now_instant = Instant::now();
        Self {
            auto,
            manual: None,
            current: auto,
            next_midnight: now_instant + duration_until_next_midnight(now),
            next_poll: now_instant + POLL_INTERVAL,
        }
    }

    pub fn current(&self) -> Season {
        self.current
    }

    /// Season computed from the local date, ignoring any DEV override.
    pub fn auto(&self) -> Season {
        self.auto
    }

    pub fn has_manual(&self) -> bool {
        self.manual.is_some()
    }

    fn sync(&mut self) -> Option<Season> {
        let effective = self.manual.unwrap_or(self.auto);
        if effective != self.current {
            self.current = effective;
            Some(effective)
        } else {
            None
        }
    }

    /// Re-checks the local date when due or when forced (focus regained).
    /// Returns the effective season when a change happened.
    pub fn refresh(&mut self, force: bool) -> Option<Season> {
        let instant = Instant::now();
        if !force && instant < self.next_midnight && instant < self.next_poll {
            return None;
        }
        let now = Local::now();
        self.auto = Season::from_date(now.date_naive());
        self.next_midnight = instant + duration_until_next_midnight(now);
        self.next_poll = instant + POLL_INTERVAL;
        self.sync()
    }

    /// Sets or clears the manual season override. Returns the new effective
    /// season when it differs from the previous one.
    pub fn set_manual(&mut self, manual: Option<Season>) -> Option<Season> {
        if self.manual == manual {
            return None;
        }
        self.manual = manual;
        self.sync()
    }

    /// Overrides the automatic season for tests only.
    #[cfg(test)]
    pub fn force_for_test(&mut self, season: Season) {
        self.auto = season;
        self.manual = None;
        self.current = season;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    #[test]
    fn calendar_boundaries() {
        assert_eq!(Season::from_date(date(2026, 12, 1)), Season::Winter);
        assert_eq!(Season::from_date(date(2026, 12, 31)), Season::Winter);
        assert_eq!(Season::from_date(date(2027, 1, 1)), Season::Winter);
        assert_eq!(Season::from_date(date(2026, 2, 28)), Season::Winter);
        assert_eq!(Season::from_date(date(2026, 3, 1)), Season::Spring);
        assert_eq!(Season::from_date(date(2026, 5, 31)), Season::Spring);
        assert_eq!(Season::from_date(date(2026, 6, 1)), Season::Summer);
        assert_eq!(Season::from_date(date(2026, 8, 31)), Season::Summer);
        assert_eq!(Season::from_date(date(2026, 9, 1)), Season::Autumn);
        assert_eq!(Season::from_date(date(2026, 11, 30)), Season::Autumn);
        assert_eq!(Season::from_date(date(2026, 12, 1)), Season::Winter);
    }

    #[test]
    fn leap_year_february_is_winter() {
        assert_eq!(Season::from_date(date(2024, 2, 29)), Season::Winter);
        assert_eq!(Season::from_date(date(2024, 3, 1)), Season::Spring);
        assert_eq!(Season::from_date(date(2000, 2, 29)), Season::Winter);
        assert_eq!(Season::from_date(date(2100, 2, 28)), Season::Winter);
    }

    #[test]
    fn new_year_transition_stays_winter() {
        assert_eq!(Season::from_date(date(2025, 12, 31)), Season::Winter);
        assert_eq!(Season::from_date(date(2026, 1, 1)), Season::Winter);
        assert_eq!(Season::from_date(date(2026, 1, 31)), Season::Winter);
    }

    #[test]
    fn midnight_duration_is_positive_and_bounded() {
        // Construct a local timestamp around noon without asserting a specific
        // timezone (the test machine may use any local timezone).
        let now = Local::now();
        let d = duration_until_next_midnight(now);
        assert!(d >= Duration::from_secs(1));
        assert!(d <= Duration::from_secs(26 * 3600));
    }

    #[test]
    fn manager_refresh_detects_changes_only_when_forced() {
        let mut mgr = SeasonManager::new();
        assert!(mgr.refresh(false).is_none());
        let actual = Season::from_local_now();
        let other = if actual == Season::Summer {
            Season::Winter
        } else {
            Season::Summer
        };
        mgr.force_for_test(other);
        assert_eq!(mgr.refresh(true), Some(actual));
        assert_eq!(mgr.current(), actual);
        assert_eq!(mgr.auto(), actual);
    }

    #[test]
    fn manual_override_and_return_to_auto() {
        let mut mgr = SeasonManager::new();
        let auto = mgr.auto();
        assert!(!mgr.has_manual());
        let manual = if auto == Season::Winter {
            Season::Summer
        } else {
            Season::Winter
        };
        assert_eq!(mgr.set_manual(Some(manual)), Some(manual));
        assert_eq!(mgr.current(), manual);
        assert!(mgr.has_manual());
        // Midnight refresh keeps the manual season while the auto season moves.
        assert!(mgr.refresh(true).is_none());
        assert_eq!(mgr.current(), manual);
        assert_eq!(mgr.auto(), auto);
        // Clearing returns to the calendar season.
        assert_eq!(mgr.set_manual(None), Some(auto));
        assert_eq!(mgr.current(), auto);
        assert!(!mgr.has_manual());
        // Setting the same value twice is a no-op.
        assert_eq!(mgr.set_manual(Some(auto)), None);
        assert_eq!(mgr.set_manual(None), None);
    }
}
