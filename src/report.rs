use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};

use std::collections::BTreeMap;

use crate::model::{
    Activity, BilledTime, MAIN_SESSION_ID, MAIN_SESSION_NAME, Milestone, MilestonePay, ProjectId,
    Rate, SessionId, TrackerData, Turn,
};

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
            Period::Today => Some(start_of_today(now)),
            Period::ThisWeek => Some(day_start(&now.timezone(), week_start_date(now))),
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

    /// Each activity's share of the total as (active, AI), rounded so the two add up to 100.
    pub fn split_percentages(&self) -> Option<(i64, i64)> {
        let total_seconds = self.total().num_seconds();
        if total_seconds <= 0 {
            return None;
        }

        let active_percent =
            (self.active_tasking.num_seconds() * 100 + total_seconds / 2) / total_seconds;

        Some((active_percent, 100 - active_percent))
    }

    fn add(&mut self, activity: Activity, duration: TimeDelta) {
        match activity {
            Activity::ActiveTasking => self.active_tasking += duration,
            Activity::AiGenerating => self.ai_generating += duration,
        }
    }
}

/// A stretch of time spent on one activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub activity: Activity,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilestoneSummary<'a> {
    pub milestone: &'a Milestone,
    /// Time spent since the previous milestone, or since the start for the first one.
    pub totals: ActivityTotals,
    /// What the milestone paid, in cents, when it has pay set.
    pub pay_cents: Option<i64>,
    /// Prompts sent since the previous milestone, across every session.
    pub turns: usize,
    /// The same prompts split by session, Main first. Sessions without turns are left out.
    pub session_turns: Vec<SessionTurns>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTurns {
    pub session_id: SessionId,
    pub name: String,
    pub turns: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilestoneProgress<'a> {
    /// Newest first.
    pub reached: Vec<MilestoneSummary<'a>>,
    /// Time since the latest milestone, or since the start when there is none.
    pub in_progress: ActivityTotals,
    /// Prompts sent since the latest milestone, across every session.
    pub in_progress_turns: usize,
    /// The same prompts split by session, Main first. Sessions without turns are left out.
    pub in_progress_session_turns: Vec<SessionTurns>,
}

impl<'a> MilestoneProgress<'a> {
    pub fn latest(&self) -> Option<&'a Milestone> {
        self.reached.first().map(|summary| summary.milestone)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Earnings {
    pub cents: i64,
    pub paid_milestones: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayTotals {
    pub date: NaiveDate,
    pub totals: ActivityTotals,
}

/// Time spent on a project since `since`, including the running timer up to `now`.
pub fn project_totals(
    data: &TrackerData,
    project_id: ProjectId,
    since: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> ActivityTotals {
    project_totals_between(data, project_id, since, now, now)
}

/// Time spent on a project inside `from..to`. A running timer counts as ending at `now`.
pub fn project_totals_between(
    data: &TrackerData,
    project_id: ProjectId,
    from: Option<DateTime<Utc>>,
    to: DateTime<Utc>,
    now: DateTime<Utc>,
) -> ActivityTotals {
    totals_between(&segments(data, &|id| id == project_id, now), from, to)
}

/// A project's segments that overlap `from..to`, cut to that range, oldest first.
pub fn project_segments_between(
    data: &TrackerData,
    project_id: ProjectId,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Vec<Segment> {
    let mut clipped: Vec<Segment> = segments(data, &|id| id == project_id, now)
        .into_iter()
        .filter_map(|segment| clip(segment, from, to))
        .collect();
    clipped.sort_by_key(|segment| segment.started_at);

    clipped
}

/// How long each of a project's milestones took, and the time since the latest one.
pub fn milestone_progress(
    data: &TrackerData,
    project_id: ProjectId,
    now: DateTime<Utc>,
) -> MilestoneProgress<'_> {
    let mut milestones: Vec<&Milestone> = data
        .milestones
        .iter()
        .filter(|milestone| milestone.project_id == project_id)
        .collect();
    milestones.sort_by_key(|milestone| milestone.reached_at);

    let project_segments = segments(data, &|id| id == project_id, now);
    let project_turns: Vec<&Turn> = data
        .turns
        .iter()
        .filter(|turn| turn.project_id == project_id)
        .collect();
    let mut reached = Vec::new();
    let mut previous_reached_at = None;
    for milestone in milestones {
        let totals = totals_between(&project_segments, previous_reached_at, milestone.reached_at);
        let pay_cents = milestone.pay.map(|pay| pay_cents(pay, totals));
        let session_turns = session_turns_between(
            data,
            &project_turns,
            previous_reached_at,
            Some(milestone.reached_at),
        );
        reached.push(MilestoneSummary {
            milestone,
            totals,
            pay_cents,
            turns: total_turns(&session_turns),
            session_turns,
        });
        previous_reached_at = Some(milestone.reached_at);
    }

    let in_progress = totals_between(&project_segments, previous_reached_at, now);
    let in_progress_session_turns =
        session_turns_between(data, &project_turns, previous_reached_at, None);
    reached.reverse();

    MilestoneProgress {
        reached,
        in_progress,
        in_progress_turns: total_turns(&in_progress_session_turns),
        in_progress_session_turns,
    }
}

/// What a milestone pays. Hourly pay uses the hours as shown, rounded to 0.01 h,
/// so the amount always equals the hours on screen times the rate.
pub fn pay_cents(pay: MilestonePay, totals: ActivityTotals) -> i64 {
    match pay.rate {
        Rate::Fixed { cents } => cents,
        Rate::Hourly { cents_per_hour } => {
            let hundredths = hundredths_of_hour(billed_duration(pay.billed_time, totals));
            hundredths.saturating_mul(cents_per_hour).saturating_add(50) / 100
        }
    }
}

/// The part of the tracked time an hourly rate pays for.
pub fn billed_duration(billed_time: BilledTime, totals: ActivityTotals) -> TimeDelta {
    match billed_time {
        BilledTime::AllTime => totals.total(),
        BilledTime::ActiveTaskingOnly => totals.active_tasking,
    }
}

/// Pay from the project's milestones reached inside `from..=to`.
pub fn earned_between(
    data: &TrackerData,
    project_id: ProjectId,
    from: Option<DateTime<Utc>>,
    to: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Earnings {
    let from = from.unwrap_or(DateTime::<Utc>::MIN_UTC);
    let progress = milestone_progress(data, project_id, now);
    let paid_amounts = progress
        .reached
        .iter()
        .filter(|summary| {
            summary.milestone.reached_at >= from && summary.milestone.reached_at <= to
        })
        .filter_map(|summary| summary.pay_cents);

    let mut earnings = Earnings::default();
    for cents in paid_amounts {
        earnings.cents += cents;
        earnings.paid_milestones += 1;
    }

    earnings
}

/// Whether the project has a default rate or any milestone with pay.
pub fn project_has_pay(data: &TrackerData, project_id: ProjectId) -> bool {
    let has_default_rate = data
        .projects
        .iter()
        .any(|project| project.id == project_id && project.default_rate.is_some());
    let has_paid_milestone = data
        .milestones
        .iter()
        .any(|milestone| milestone.project_id == project_id && milestone.pay.is_some());

    has_default_rate || has_paid_milestone
}

/// Monday to Sunday of the week containing `now`, across all projects.
pub fn week_by_day<Tz: TimeZone>(data: &TrackerData, now: &DateTime<Tz>) -> Vec<DayTotals> {
    let timezone = now.timezone();
    let now_utc = now.with_timezone(&Utc);
    let all_segments = segments(data, &|_| true, now_utc);
    let monday = week_start_date(now);

    (0..7)
        .map(|offset| {
            let date = monday + Days::new(offset);
            let from = day_start(&timezone, date);
            let to = day_start(&timezone, date + Days::new(1));
            DayTotals {
                date,
                totals: totals_between(&all_segments, Some(from), to),
            }
        })
        .collect()
}

/// The hours after `day_start` a day timeline should cover: at least 09:00 to 18:00,
/// widened to whole hours so every segment and milestone fits.
pub fn timeline_hours(
    day_start: DateTime<Utc>,
    segments: &[Segment],
    milestones: &[DateTime<Utc>],
) -> (i64, i64) {
    let mut first_hour = 9;
    let mut last_hour = 18;

    let segment_bounds = segments
        .iter()
        .map(|segment| (segment.started_at, segment.ended_at));
    let milestone_bounds = milestones
        .iter()
        .map(|reached_at| (*reached_at, *reached_at));
    for (started_at, ended_at) in segment_bounds.chain(milestone_bounds) {
        first_hour = first_hour.min((started_at - day_start).num_hours());
        last_hour = last_hour.max(hours_rounded_up(ended_at - day_start));
    }

    (first_hour.max(0), last_hour.min(24))
}

pub fn start_of_today<Tz: TimeZone>(now: &DateTime<Tz>) -> DateTime<Utc> {
    day_start(&now.timezone(), now.date_naive())
}

pub fn format_duration(duration: TimeDelta) -> String {
    let total_seconds = duration.num_seconds().max(0);
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;

    format!("{hours}:{minutes:02}:{seconds:02}")
}

/// Hours as a decimal rounded to two places, for timesheets: 30 minutes is "0.50".
pub fn format_decimal_hours(duration: TimeDelta) -> String {
    let hundredths_of_hour = hundredths_of_hour(duration);

    format!(
        "{}.{:02}",
        hundredths_of_hour / 100,
        hundredths_of_hour % 100
    )
}

/// Hours rounded to the nearest hundredth, as a whole number: 30 minutes is 50.
fn hundredths_of_hour(duration: TimeDelta) -> i64 {
    let total_seconds = duration.num_seconds().max(0);

    (total_seconds * 100 + 1800) / 3600
}

/// Finished entries plus the running timer, which ends at `now`.
fn segments(
    data: &TrackerData,
    includes_project: &dyn Fn(ProjectId) -> bool,
    now: DateTime<Utc>,
) -> Vec<Segment> {
    let finished = data
        .entries
        .iter()
        .filter(|entry| includes_project(entry.project_id))
        .map(|entry| Segment {
            activity: entry.activity,
            started_at: entry.started_at,
            ended_at: entry.ended_at,
        });
    let running = data
        .running
        .filter(|running| includes_project(running.project_id))
        .map(|running| Segment {
            activity: running.activity,
            started_at: running.started_at,
            ended_at: now,
        });

    finished.chain(running).collect()
}

fn totals_between(
    segments: &[Segment],
    from: Option<DateTime<Utc>>,
    to: DateTime<Utc>,
) -> ActivityTotals {
    let from = from.unwrap_or(DateTime::<Utc>::MIN_UTC);
    let mut totals = ActivityTotals::default();

    for segment in segments {
        if let Some(clipped) = clip(*segment, from, to) {
            totals.add(clipped.activity, clipped.ended_at - clipped.started_at);
        }
    }

    totals
}

/// The name a session is shown under. Main is never stored, so it is named here.
pub fn session_name(data: &TrackerData, session_id: SessionId) -> String {
    if session_id == MAIN_SESSION_ID {
        return MAIN_SESSION_NAME.to_string();
    }

    data.sessions
        .iter()
        .find(|session| session.id == session_id)
        .map(|session| session.name.clone())
        .unwrap_or_else(|| format!("Session {session_id}"))
}

/// Turns started after `after` and no later than `until`, counted per session.
/// An open end counts everything.
fn session_turns_between(
    data: &TrackerData,
    turns: &[&Turn],
    after: Option<DateTime<Utc>>,
    until: Option<DateTime<Utc>>,
) -> Vec<SessionTurns> {
    let mut counts: BTreeMap<SessionId, usize> = BTreeMap::new();
    let turns_in_range = turns
        .iter()
        .filter(|turn| after.is_none_or(|after| turn.started_at > after))
        .filter(|turn| until.is_none_or(|until| turn.started_at <= until));
    for turn in turns_in_range {
        *counts.entry(turn.session_id).or_default() += 1;
    }

    counts
        .into_iter()
        .map(|(session_id, turns)| SessionTurns {
            session_id,
            name: session_name(data, session_id),
            turns,
        })
        .collect()
}

fn total_turns(session_turns: &[SessionTurns]) -> usize {
    session_turns.iter().map(|session| session.turns).sum()
}

fn clip(segment: Segment, from: DateTime<Utc>, to: DateTime<Utc>) -> Option<Segment> {
    let started_at = segment.started_at.max(from);
    let ended_at = segment.ended_at.min(to);
    if ended_at <= started_at {
        return None;
    }

    Some(Segment {
        activity: segment.activity,
        started_at,
        ended_at,
    })
}

fn hours_rounded_up(duration: TimeDelta) -> i64 {
    (duration.num_seconds() + 3599).div_euclid(3600)
}

fn week_start_date<Tz: TimeZone>(now: &DateTime<Tz>) -> NaiveDate {
    let days_since_monday = u64::from(now.weekday().num_days_from_monday());

    now.date_naive() - Days::new(days_since_monday)
}

fn day_start<Tz: TimeZone>(timezone: &Tz, date: NaiveDate) -> DateTime<Utc> {
    let midnight = date.and_time(NaiveTime::MIN);

    // In zones where a DST change skips midnight, the day starts an hour later.
    let local_start = timezone
        .from_local_datetime(&midnight)
        .earliest()
        .or_else(|| {
            timezone
                .from_local_datetime(&(midnight + TimeDelta::hours(1)))
                .earliest()
        });

    match local_start {
        Some(start) => start.with_timezone(&Utc),
        None => midnight.and_utc(),
    }
}
