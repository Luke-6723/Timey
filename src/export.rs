use std::{fmt::Display, fs::File, io::Write, path::Path};

use chrono::{DateTime, Local, TimeZone, Utc};

use crate::{
    model::TrackerData,
    report::{format_decimal_hours, format_duration},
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
