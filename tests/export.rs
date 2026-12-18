use chrono::{DateTime, FixedOffset, TimeZone, Utc};
use timey::export::{write_csv, write_milestones_csv};
use timey::model::{
    Activity, BilledTime, MAIN_SESSION_ID, Milestone, MilestonePay, Project, Rate, RunningTimer,
    TimeEntry, TrackerData, Turn,
};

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
            default_rate: None,
            currency: "$".to_string(),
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
        turns: Vec::new(),
        sessions: Vec::new(),
        next_session_id: 1,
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

#[test]
fn milestones_csv_lists_time_and_pay_oldest_first() {
    let data = TrackerData {
        projects: vec![Project {
            id: 0,
            name: "Timey".to_string(),
            default_rate: None,
            currency: "£".to_string(),
        }],
        entries: vec![
            TimeEntry {
                project_id: 0,
                activity: Activity::ActiveTasking,
                started_at: utc(9, 0),
                ended_at: utc(9, 40),
            },
            TimeEntry {
                project_id: 0,
                activity: Activity::AiGenerating,
                started_at: utc(9, 40),
                ended_at: utc(10, 0),
            },
            TimeEntry {
                project_id: 0,
                activity: Activity::ActiveTasking,
                started_at: utc(10, 0),
                ended_at: utc(10, 30),
            },
        ],
        running: None,
        next_project_id: 1,
        turns: vec![Turn {
            project_id: 0,
            started_at: utc(9, 40),
            session_id: MAIN_SESSION_ID,
        }],
        sessions: Vec::new(),
        next_session_id: 1,
        milestones: vec![
            Milestone {
                project_id: 0,
                name: "Unpaid".to_string(),
                reached_at: utc(10, 45),
                pay: None,
            },
            Milestone {
                project_id: 0,
                name: "Login".to_string(),
                reached_at: utc(10, 0),
                pay: Some(MilestonePay {
                    rate: Rate::Hourly {
                        cents_per_hour: 4_000,
                    },
                    billed_time: BilledTime::ActiveTaskingOnly,
                }),
            },
            Milestone {
                project_id: 0,
                name: "Deploy".to_string(),
                reached_at: utc(10, 30),
                pay: Some(MilestonePay {
                    rate: Rate::Fixed { cents: 50_000 },
                    billed_time: BilledTime::AllTime,
                }),
            },
        ],
    };
    let plus_one_hour = FixedOffset::east_opt(3600).expect("offset should be valid");
    let mut output = Vec::new();

    write_milestones_csv(&data, &plus_one_hour, utc(12, 0), &mut output)
        .expect("csv should be written");

    let csv_text = String::from_utf8(output).expect("csv should be utf-8");
    let expected = "\
project,milestone,reached,duration,duration_hours,turns,session_turns,billed_hours,pay_type,hourly_rate,amount,currency
Timey,Login,2026-12-18 11:00:00,1:00:00,1.00,1,Main: 1,0.67,hourly,40.00,26.80,£
Timey,Deploy,2026-12-18 11:30:00,0:30:00,0.50,0,,,fixed,,500.00,£
Timey,Unpaid,2026-12-18 11:45:00,0:00:00,0.00,0,,,,,,
";
    assert_eq!(csv_text, expected);
}
