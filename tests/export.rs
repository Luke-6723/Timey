use chrono::{DateTime, FixedOffset, TimeZone, Utc};
use timey::export::write_csv;
use timey::model::{Activity, Project, RunningTimer, TimeEntry, TrackerData};

fn utc(hour: u32, minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 18, hour, minute, 0)
        .single()
        .expect("test timestamp should be valid")
}

#[test]
fn csv_lists_finished_entries_oldest_first_in_local_time() {
    let data = TrackerData {
        projects: vec![Project {
            id: 0,
            name: "Timey, desktop".to_string(),
        }],
        entries: vec![
            TimeEntry {
                project_id: 0,
                activity: Activity::AiGenerating,
                started_at: utc(9, 30),
                ended_at: utc(9, 32),
            },
            TimeEntry {
                project_id: 0,
                activity: Activity::ActiveTasking,
                started_at: utc(9, 0),
                ended_at: utc(9, 30),
            },
        ],
        running: Some(RunningTimer {
            project_id: 0,
            activity: Activity::ActiveTasking,
            started_at: utc(9, 32),
        }),
        next_project_id: 1,
        milestones: Vec::new(),
    };
    let plus_one_hour = FixedOffset::east_opt(3600).expect("offset should be valid");
    let mut output = Vec::new();

    write_csv(&data, &plus_one_hour, &mut output).expect("csv should be written");

    let csv_text = String::from_utf8(output).expect("csv should be utf-8");
    let expected = "\
project,activity,start,end,duration,duration_hours,duration_seconds
\"Timey, desktop\",Active Tasking,2026-12-18 10:00:00,2026-12-18 10:30:00,0:30:00,0.50,1800
\"Timey, desktop\",AI Generating,2026-12-18 10:30:00,2026-12-18 10:32:00,0:02:00,0.03,120
";
    assert_eq!(csv_text, expected);
}
