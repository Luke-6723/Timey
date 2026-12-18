use chrono::{DateTime, Datelike, Days, NaiveTime, TimeDelta, TimeZone, Utc};

use crate::model::{Activity, ProjectId, TrackerData};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    ThisWeek,
    AllTime,
}

impl Period {
    pub const ALL: [Period; 3] = [Period::Today, Period::ThisWeek, Period::AllTime];

    pub fn label(self) -> &'static str {
        match self {
            Period::Today => "Today",
            Period::ThisWeek => "This week",
            Period::AllTime => "All time",
        }
    }

    /// When the period began, in the time zone of `now`. Weeks start on Monday.
    /// `None` means the period has no start.
    pub fn start<Tz: TimeZone>(self, now: &DateTime<Tz>) -> Option<DateTime<Utc>> {
        match self {
            Period::Today => Some(start_of_day(now, 0)),
            Period::ThisWeek => {
                let days_since_monday = u64::from(now.weekday().num_days_from_monday());
                Some(start_of_day(now, days_since_monday))
            }
            Period::AllTime => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActivityTotals {
    pub active_tasking: TimeDelta,
    pub ai_generating: TimeDelta,
}

impl ActivityTotals {
    pub fn total(&self) -> TimeDelta {
        self.active_tasking + self.ai_generating
    }

    fn add(&mut self, activity: Activity, duration: TimeDelta) {
        match activity {
            Activity::ActiveTasking => self.active_tasking += duration,
            Activity::AiGenerating => self.ai_generating += duration,
        }
    }
}

/// Time spent on a project since `since`, including the running timer up to `now`.
pub fn project_totals(
    data: &TrackerData,
    project_id: ProjectId,
    since: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> ActivityTotals {
    let mut totals = ActivityTotals::default();

    let project_entries = data
        .entries
        .iter()
        .filter(|entry| entry.project_id == project_id);
    for entry in project_entries {
        totals.add(
            entry.activity,
            time_since(entry.started_at, entry.ended_at, since),
        );
    }

    let running_on_project = data
        .running
        .filter(|running| running.project_id == project_id);
    if let Some(running) = running_on_project {
        totals.add(running.activity, time_since(running.started_at, now, since));
    }

    totals
}

pub fn format_duration(duration: TimeDelta) -> String {
    let total_seconds = duration.num_seconds().max(0);
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;

    format!("{hours}:{minutes:02}:{seconds:02}")
}

fn time_since(
    started_at: DateTime<Utc>,
    ended_at: DateTime<Utc>,
    since: Option<DateTime<Utc>>,
) -> TimeDelta {
    let counted_from = match since {
        Some(since) if since > started_at => since,
        _ => started_at,
    };

    if ended_at <= counted_from {
        return TimeDelta::zero();
    }

    ended_at - counted_from
}

fn start_of_day<Tz: TimeZone>(now: &DateTime<Tz>, days_back: u64) -> DateTime<Utc> {
    let timezone = now.timezone();
    let midnight = (now.date_naive() - Days::new(days_back)).and_time(NaiveTime::MIN);

    // In zones where a DST change skips midnight, the day starts an hour later.
    let day_start = timezone
        .from_local_datetime(&midnight)
        .earliest()
        .or_else(|| {
            timezone
                .from_local_datetime(&(midnight + TimeDelta::hours(1)))
                .earliest()
        });

    match day_start {
        Some(day_start) => day_start.with_timezone(&Utc),
        None => now.with_timezone(&Utc),
    }
}
