use chrono::{DateTime, FixedOffset, TimeDelta, TimeZone, Utc};
use timey::model::{
    Activity, BilledTime, MAIN_SESSION_ID, Milestone, MilestonePay, Project, Rate, RunningTimer,
    Session, TimeEntry, TrackerData, Turn,
};
use timey::report::{
    ActivityTotals, Period, Segment, SessionTurns, earned_between, format_decimal_hours,
    format_duration, milestone_progress, pay_cents, project_has_pay, project_segments_between,
    project_totals, project_totals_between, timeline_hours, week_by_day,
};

fn utc(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, day, hour, minute, 0)
        .single()
        .expect("test timestamp should be valid")
}

fn entry(
    project_id: u64,
    activity: Activity,
    started_at: DateTime<Utc>,
    ended_at: DateTime<Utc>,
) -> TimeEntry {
    TimeEntry {
        project_id,
        activity,
        started_at,
        ended_at,
    }
}

fn data_with_entries(entries: Vec<TimeEntry>, running: Option<RunningTimer>) -> TrackerData {
    TrackerData {
        projects: vec![
            Project {
                id: 0,
                name: "Timey".to_string(),
                default_rate: None,
                currency: "$".to_string(),
            },
            Project {
                id: 1,
                name: "Helideck".to_string(),
                default_rate: None,
                currency: "$".to_string(),
            },
        ],
        entries,
        running,
        next_project_id: 2,
        turns: Vec::new(),
        sessions: Vec::new(),
        next_session_id: 1,
        milestones: Vec::new(),
    }
}

#[test]
fn format_duration_pads_minutes_and_seconds() {
    assert_eq!(format_duration(TimeDelta::zero()), "0:00:00");
    assert_eq!(format_duration(TimeDelta::seconds(3725)), "1:02:05");
    assert_eq!(format_duration(TimeDelta::hours(30)), "30:00:00");
}

#[test]
fn format_duration_shows_negative_as_zero() {
    assert_eq!(format_duration(TimeDelta::seconds(-5)), "0:00:00");
}

#[test]
fn project_totals_sum_entries_by_activity() {
    let data = data_with_entries(
        vec![
            entry(0, Activity::ActiveTasking, utc(18, 9, 0), utc(18, 9, 20)),
            entry(0, Activity::AiGenerating, utc(18, 9, 20), utc(18, 9, 25)),
            entry(0, Activity::ActiveTasking, utc(18, 9, 25), utc(18, 9, 40)),
        ],
        None,
    );

    let totals = project_totals(&data, 0, None, utc(18, 12, 0));

    assert_eq!(
        totals,
        ActivityTotals {
            active_tasking: TimeDelta::minutes(35),
            ai_generating: TimeDelta::minutes(5),
        }
    );
    assert_eq!(totals.total(), TimeDelta::minutes(40));
}

#[test]
fn project_totals_include_running_timer_up_to_now() {
    let running = RunningTimer {
        project_id: 0,
        activity: Activity::AiGenerating,
        started_at: utc(18, 10, 0),
    };
    let data = data_with_entries(Vec::new(), Some(running));

    let totals = project_totals(&data, 0, None, utc(18, 10, 12));

    assert_eq!(totals.ai_generating, TimeDelta::minutes(12));
}

#[test]
fn project_totals_count_only_time_after_period_start() {
    let data = data_with_entries(
        vec![entry(
            0,
            Activity::ActiveTasking,
            utc(17, 23, 30),
            utc(18, 0, 45),
        )],
        None,
    );

    let totals = project_totals(&data, 0, Some(utc(18, 0, 0)), utc(18, 12, 0));

    assert_eq!(totals.active_tasking, TimeDelta::minutes(45));
}

#[test]
fn project_totals_ignore_other_projects() {
    let running = RunningTimer {
        project_id: 1,
        activity: Activity::ActiveTasking,
        started_at: utc(18, 10, 0),
    };
    let data = data_with_entries(
        vec![entry(
            1,
            Activity::AiGenerating,
            utc(18, 9, 0),
            utc(18, 9, 30),
        )],
        Some(running),
    );

    let totals = project_totals(&data, 0, None, utc(18, 11, 0));

    assert_eq!(totals, ActivityTotals::default());
}

#[test]
fn today_starts_at_local_midnight() {
    let plus_two_hours = FixedOffset::east_opt(2 * 3600).expect("offset should be valid");
    let local_now = utc(16, 8, 0).with_timezone(&plus_two_hours);

    assert_eq!(Period::Today.start(&local_now), Some(utc(15, 22, 0)));
}

#[test]
fn this_week_starts_at_monday_local_midnight() {
    let plus_two_hours = FixedOffset::east_opt(2 * 3600).expect("offset should be valid");
    let wednesday_morning = utc(16, 8, 0).with_timezone(&plus_two_hours);

    assert_eq!(
        Period::ThisWeek.start(&wednesday_morning),
        Some(utc(13, 22, 0))
    );
}

#[test]
fn all_time_has_no_start() {
    assert_eq!(Period::AllTime.start(&utc(16, 8, 0)), None);
}

#[test]
fn decimal_hours_round_to_two_places() {
    assert_eq!(format_decimal_hours(TimeDelta::minutes(30)), "0.50");
    assert_eq!(format_decimal_hours(TimeDelta::minutes(62)), "1.03");
    assert_eq!(format_decimal_hours(TimeDelta::hours(8)), "8.00");
    assert_eq!(format_decimal_hours(TimeDelta::zero()), "0.00");
}

#[test]
fn split_percentages_add_up_to_one_hundred() {
    let totals = ActivityTotals {
        active_tasking: TimeDelta::seconds(2),
        ai_generating: TimeDelta::seconds(1),
    };

    assert_eq!(totals.split_percentages(), Some((67, 33)));
    assert_eq!(ActivityTotals::default().split_percentages(), None);
}

#[test]
fn project_totals_between_cut_entries_at_both_ends() {
    let data = data_with_entries(
        vec![entry(
            0,
            Activity::ActiveTasking,
            utc(18, 9, 0),
            utc(18, 11, 0),
        )],
        None,
    );

    let totals = project_totals_between(
        &data,
        0,
        Some(utc(18, 9, 30)),
        utc(18, 10, 0),
        utc(18, 12, 0),
    );

    assert_eq!(totals.active_tasking, TimeDelta::minutes(30));
}

#[test]
fn milestone_progress_times_each_milestone_from_the_previous_one() {
    let mut data = data_with_entries(
        vec![
            entry(0, Activity::ActiveTasking, utc(18, 9, 0), utc(18, 9, 40)),
            entry(0, Activity::AiGenerating, utc(18, 9, 40), utc(18, 10, 0)),
            entry(0, Activity::ActiveTasking, utc(18, 10, 0), utc(18, 10, 30)),
        ],
        Some(RunningTimer {
            project_id: 0,
            activity: Activity::AiGenerating,
            started_at: utc(18, 10, 30),
        }),
    );
    data.milestones = vec![
        Milestone {
            project_id: 0,
            name: "Second".to_string(),
            reached_at: utc(18, 10, 15),
            pay: None,
        },
        Milestone {
            project_id: 0,
            name: "First".to_string(),
            reached_at: utc(18, 9, 30),
            pay: None,
        },
        Milestone {
            project_id: 1,
            name: "Other project".to_string(),
            reached_at: utc(18, 9, 45),
            pay: None,
        },
    ];

    let progress = milestone_progress(&data, 0, utc(18, 10, 40));

    let names: Vec<&str> = progress
        .reached
        .iter()
        .map(|summary| summary.milestone.name.as_str())
        .collect();
    assert_eq!(names, vec!["Second", "First"]);
    assert_eq!(
        progress.latest().map(|milestone| milestone.name.as_str()),
        Some("Second")
    );
    assert_eq!(
        progress.reached[1].totals,
        ActivityTotals {
            active_tasking: TimeDelta::minutes(30),
            ai_generating: TimeDelta::zero(),
        }
    );
    assert_eq!(
        progress.reached[0].totals,
        ActivityTotals {
            active_tasking: TimeDelta::minutes(25),
            ai_generating: TimeDelta::minutes(20),
        }
    );
    assert_eq!(
        progress.in_progress,
        ActivityTotals {
            active_tasking: TimeDelta::minutes(15),
            ai_generating: TimeDelta::minutes(10),
        }
    );
}

#[test]
fn milestone_progress_without_milestones_counts_everything_as_in_progress() {
    let data = data_with_entries(
        vec![entry(
            0,
            Activity::ActiveTasking,
            utc(18, 9, 0),
            utc(18, 9, 20),
        )],
        None,
    );

    let progress = milestone_progress(&data, 0, utc(18, 12, 0));

    assert!(progress.reached.is_empty());
    assert_eq!(progress.in_progress.active_tasking, TimeDelta::minutes(20));
}

#[test]
fn week_by_day_splits_all_projects_by_local_day() {
    let data = data_with_entries(
        vec![
            entry(0, Activity::ActiveTasking, utc(14, 9, 0), utc(14, 10, 0)),
            entry(1, Activity::AiGenerating, utc(14, 11, 0), utc(14, 11, 30)),
            entry(0, Activity::ActiveTasking, utc(16, 23, 30), utc(17, 0, 30)),
        ],
        None,
    );
    let friday_noon = utc(18, 12, 0).with_timezone(&Utc);

    let days = week_by_day(&data, &friday_noon);

    assert_eq!(days.len(), 7);
    assert_eq!(days[0].totals.active_tasking, TimeDelta::hours(1));
    assert_eq!(days[0].totals.ai_generating, TimeDelta::minutes(30));
    assert_eq!(days[2].totals.active_tasking, TimeDelta::minutes(30));
    assert_eq!(days[3].totals.active_tasking, TimeDelta::minutes(30));
    assert_eq!(days[6].totals, ActivityTotals::default());
}

#[test]
fn project_segments_between_are_cut_to_the_range_and_sorted() {
    let data = data_with_entries(
        vec![
            entry(0, Activity::AiGenerating, utc(18, 10, 0), utc(18, 10, 30)),
            entry(0, Activity::ActiveTasking, utc(17, 23, 0), utc(18, 1, 0)),
        ],
        None,
    );

    let segments = project_segments_between(&data, 0, utc(18, 0, 0), utc(19, 0, 0), utc(18, 12, 0));

    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0].started_at, utc(18, 0, 0));
    assert_eq!(segments[0].ended_at, utc(18, 1, 0));
    assert_eq!(segments[1].activity, Activity::AiGenerating);
}

#[test]
fn timeline_hours_default_to_working_day_and_widen_to_fit() {
    let day_start = utc(18, 0, 0);
    let late_segment = Segment {
        activity: Activity::ActiveTasking,
        started_at: utc(18, 7, 30),
        ended_at: utc(18, 19, 10),
    };

    assert_eq!(timeline_hours(day_start, &[], &[]), (9, 18));
    assert_eq!(timeline_hours(day_start, &[late_segment], &[]), (7, 20));
    assert_eq!(timeline_hours(day_start, &[], &[utc(18, 21, 0)]), (9, 21));
}

fn hourly(cents_per_hour: i64, billed_time: BilledTime) -> MilestonePay {
    MilestonePay {
        rate: Rate::Hourly { cents_per_hour },
        billed_time,
    }
}

fn milestone(name: &str, reached_at: DateTime<Utc>, pay: Option<MilestonePay>) -> Milestone {
    Milestone {
        project_id: 0,
        name: name.to_string(),
        reached_at,
        pay,
    }
}

#[test]
fn hourly_pay_uses_hours_rounded_as_shown() {
    let totals = ActivityTotals {
        active_tasking: TimeDelta::minutes(40),
        ai_generating: TimeDelta::minutes(15),
    };

    // 55 minutes shows as 0.92 h, and 0.92 h at $40 is $36.80.
    assert_eq!(pay_cents(hourly(4_000, BilledTime::AllTime), totals), 3_680);
    // 40 minutes shows as 0.67 h, and 0.67 h at $40 is $26.80.
    assert_eq!(
        pay_cents(hourly(4_000, BilledTime::ActiveTaskingOnly), totals),
        2_680
    );
}

#[test]
fn fixed_pay_ignores_time() {
    let pay = MilestonePay {
        rate: Rate::Fixed { cents: 50_000 },
        billed_time: BilledTime::ActiveTaskingOnly,
    };

    assert_eq!(pay_cents(pay, ActivityTotals::default()), 50_000);
}

#[test]
fn milestone_progress_includes_each_milestones_pay() {
    let mut data = data_with_entries(
        vec![entry(
            0,
            Activity::ActiveTasking,
            utc(18, 9, 0),
            utc(18, 10, 0),
        )],
        None,
    );
    data.milestones = vec![
        milestone(
            "Paid",
            utc(18, 9, 30),
            Some(hourly(6_000, BilledTime::AllTime)),
        ),
        milestone("Unpaid", utc(18, 10, 0), None),
    ];

    let progress = milestone_progress(&data, 0, utc(18, 12, 0));

    assert_eq!(progress.reached[0].pay_cents, None);
    assert_eq!(progress.reached[1].pay_cents, Some(3_000));
}

#[test]
fn earned_between_counts_milestones_reached_in_the_range() {
    let mut data = data_with_entries(Vec::new(), None);
    let fixed = |cents| {
        Some(MilestonePay {
            rate: Rate::Fixed { cents },
            billed_time: BilledTime::AllTime,
        })
    };
    data.milestones = vec![
        milestone("Yesterday", utc(17, 12, 0), fixed(10_000)),
        milestone("Today", utc(18, 9, 0), fixed(50_000)),
        milestone("Also today", utc(18, 11, 0), fixed(2_500)),
    ];

    let today = earned_between(
        &data,
        0,
        Some(utc(18, 0, 0)),
        utc(18, 12, 0),
        utc(18, 12, 0),
    );
    let all_time = earned_between(&data, 0, None, utc(18, 12, 0), utc(18, 12, 0));

    assert_eq!(today.cents, 52_500);
    assert_eq!(today.paid_milestones, 2);
    assert_eq!(all_time.cents, 62_500);
    assert_eq!(all_time.paid_milestones, 3);
}

#[test]
fn project_has_pay_checks_default_rate_and_milestones() {
    let mut data = data_with_entries(Vec::new(), None);
    assert!(!project_has_pay(&data, 0));

    data.projects[1].default_rate = Some(Rate::Hourly {
        cents_per_hour: 4_000,
    });
    data.milestones = vec![milestone(
        "Paid",
        utc(18, 9, 0),
        Some(hourly(4_000, BilledTime::AllTime)),
    )];

    assert!(project_has_pay(&data, 0));
    assert!(project_has_pay(&data, 1));
}

#[test]
fn milestone_progress_counts_turns_per_milestone() {
    let mut data = data_with_entries(Vec::new(), None);
    let turn = |project_id, started_at| Turn {
        project_id,
        started_at,
        session_id: MAIN_SESSION_ID,
    };
    data.turns = vec![
        turn(0, utc(18, 9, 0)),
        turn(0, utc(18, 9, 20)),
        turn(1, utc(18, 9, 25)),
        turn(0, utc(18, 9, 30)),
        turn(0, utc(18, 10, 5)),
        turn(0, utc(18, 11, 0)),
    ];
    data.milestones = vec![
        milestone("First", utc(18, 9, 30), None),
        milestone("Second", utc(18, 10, 30), None),
    ];

    let progress = milestone_progress(&data, 0, utc(18, 12, 0));

    assert_eq!(progress.reached[1].turns, 3);
    assert_eq!(progress.reached[0].turns, 1);
    assert_eq!(progress.in_progress_turns, 1);
}

#[test]
fn milestone_progress_splits_turns_by_session() {
    let mut data = data_with_entries(Vec::new(), None);
    data.sessions = vec![Session {
        id: 1,
        project_id: 0,
        name: "API terminal".to_string(),
        closed_at: Some(utc(18, 11, 0)),
    }];
    let turn = |session_id, started_at| Turn {
        project_id: 0,
        started_at,
        session_id,
    };
    data.turns = vec![
        turn(1, utc(18, 9, 5)),
        turn(MAIN_SESSION_ID, utc(18, 9, 10)),
        turn(1, utc(18, 9, 15)),
        turn(MAIN_SESSION_ID, utc(18, 10, 30)),
    ];
    data.milestones = vec![milestone("First", utc(18, 9, 30), None)];

    let progress = milestone_progress(&data, 0, utc(18, 12, 0));

    let first = &progress.reached[0];
    assert_eq!(first.turns, 3);
    assert_eq!(
        first.session_turns,
        vec![
            SessionTurns {
                session_id: MAIN_SESSION_ID,
                name: "Main".to_string(),
                turns: 1,
            },
            SessionTurns {
                session_id: 1,
                name: "API terminal".to_string(),
                turns: 2,
            },
        ]
    );
    assert_eq!(progress.in_progress_turns, 1);
    assert_eq!(progress.in_progress_session_turns.len(), 1);
}
