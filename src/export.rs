use std::{fmt::Display, fs::File, io::Write, path::Path};

use chrono::{DateTime, Local, TimeZone, Utc};

use crate::{
    model::{Project, Rate, TrackerData},
    money::format_plain_amount,
    report::{
        MilestoneSummary, billed_duration, format_decimal_hours, format_duration,
        milestone_progress,
    },
};

const TIMESTAMP_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

/// Writes every finished time entry as CSV, oldest first, with times in `timezone`.
/// A timer that is still running is not included.
pub fn write_csv<W, Tz>(data: &TrackerData, timezone: &Tz, writer: W) -> Result<(), csv::Error>
where
    W: Write,
    Tz: TimeZone,
    Tz::Offset: Display,
{
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "project",
        "activity",
        "start",
        "end",
        "duration",
        "duration_hours",
        "duration_seconds",
    ])?;

    let mut entries: Vec<_> = data.entries.iter().collect();
    entries.sort_by_key(|entry| entry.started_at);

    for entry in entries {
        let project_name = data
            .projects
            .iter()
            .find(|project| project.id == entry.project_id)
            .map(|project| project.name.as_str())
            .unwrap_or_default();

        csv_writer.write_record([
            project_name.to_string(),
            entry.activity.label().to_string(),
            format_timestamp(entry.started_at, timezone),
            format_timestamp(entry.ended_at, timezone),
            format_duration(entry.duration()),
            format_decimal_hours(entry.duration()),
            entry.duration().num_seconds().to_string(),
        ])?;
    }

    csv_writer.flush()?;

    Ok(())
}

pub fn export_csv_file(data: &TrackerData, path: &Path) -> Result<(), csv::Error> {
    let file = File::create(path)?;

    write_csv(data, &Local, file)
}

/// Writes one row per milestone, oldest first, with the time it took and what it paid.
pub fn write_milestones_csv<W, Tz>(
    data: &TrackerData,
    timezone: &Tz,
    now: DateTime<Utc>,
    writer: W,
) -> Result<(), csv::Error>
where
    W: Write,
    Tz: TimeZone,
    Tz::Offset: Display,
{
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "project",
        "milestone",
        "reached",
        "duration",
        "duration_hours",
        "turns",
        "session_turns",
        "billed_hours",
        "pay_type",
        "hourly_rate",
        "amount",
        "currency",
    ])?;

    let mut rows: Vec<(&Project, MilestoneSummary)> = data
        .projects
        .iter()
        .flat_map(|project| {
            milestone_progress(data, project.id, now)
                .reached
                .into_iter()
                .map(move |summary| (project, summary))
        })
        .collect();
    rows.sort_by_key(|(_, summary)| summary.milestone.reached_at);

    for (project, summary) in rows {
        let mut record = vec![
            project.name.clone(),
            summary.milestone.name.clone(),
            format_timestamp(summary.milestone.reached_at, timezone),
            format_duration(summary.totals.total()),
            format_decimal_hours(summary.totals.total()),
            summary.turns.to_string(),
            format_session_turns(&summary),
        ];
        record.extend(pay_columns(&summary, &project.currency));
        csv_writer.write_record(record)?;
    }

    csv_writer.flush()?;

    Ok(())
}

pub fn export_milestones_csv_file(
    data: &TrackerData,
    path: &Path,
    now: DateTime<Utc>,
) -> Result<(), csv::Error> {
    let file = File::create(path)?;

    write_milestones_csv(data, &Local, now, file)
}

/// "Main: 5; API terminal: 3". Empty when the milestone had no turns.
fn format_session_turns(summary: &MilestoneSummary) -> String {
    summary
        .session_turns
        .iter()
        .map(|session| format!("{}: {}", session.name, session.turns))
        .collect::<Vec<_>>()
        .join("; ")
}

/// billed_hours, pay_type, hourly_rate, amount and currency; blank for a milestone without pay.
fn pay_columns(summary: &MilestoneSummary, currency: &str) -> [String; 5] {
    let (Some(pay), Some(amount)) = (summary.milestone.pay, summary.pay_cents) else {
        return Default::default();
    };
    let amount = format_plain_amount(amount);

    match pay.rate {
        Rate::Hourly { cents_per_hour } => [
            format_decimal_hours(billed_duration(pay.billed_time, summary.totals)),
            "hourly".to_string(),
            format_plain_amount(cents_per_hour),
            amount,
            currency.to_string(),
        ],
        Rate::Fixed { .. } => [
            String::new(),
            "fixed".to_string(),
            String::new(),
            amount,
            currency.to_string(),
        ],
    }
}

fn format_timestamp<Tz>(timestamp: DateTime<Utc>, timezone: &Tz) -> String
where
    Tz: TimeZone,
    Tz::Offset: Display,
{
    timestamp
        .with_timezone(timezone)
        .format(TIMESTAMP_FORMAT)
        .to_string()
}
