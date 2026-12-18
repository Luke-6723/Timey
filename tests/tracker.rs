use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use timey::model::{Activity, BilledTime, MAIN_SESSION_ID, MilestonePay, Rate, TimeEntry};
use timey::tracker::{Tracker, TrackerError};

fn minutes_after_nine(minutes: i64) -> DateTime<Utc> {
    let nine_am = Utc
        .with_ymd_and_hms(2026, 12, 18, 9, 0, 0)
        .single()
        .expect("test timestamp should be valid");

    nine_am + TimeDelta::minutes(minutes)
}

fn tracker_with_project(name: &str) -> (Tracker, u64) {
    let mut tracker = Tracker::default();
    let project_id = tracker
        .add_project(name)
        .expect("test project should be added");

    (tracker, project_id)
}

#[test]
fn add_project_trims_name_and_assigns_increasing_ids() {
    let mut tracker = Tracker::default();

    let first_id = tracker
        .add_project("  Timey  ")
        .expect("first project should be added");
    let second_id = tracker
        .add_project("Helideck")
        .expect("second project should be added");

    assert_eq!(first_id, 0);
    assert_eq!(second_id, 1);
    assert_eq!(
        tracker
            .project(first_id)
            .map(|project| project.name.as_str()),
        Some("Timey")
    );
}

#[test]
fn add_project_rejects_empty_name() {
    let mut tracker = Tracker::default();

    assert_eq!(
        tracker.add_project("   "),
        Err(TrackerError::EmptyProjectName)
    );
}

#[test]
fn add_project_rejects_duplicate_name_ignoring_case() {
    let (mut tracker, _) = tracker_with_project("Timey");

    assert_eq!(
        tracker.add_project("TIMEY"),
        Err(TrackerError::DuplicateProjectName("TIMEY".to_string()))
    );
}

#[test]
fn rename_project_allows_changing_case_of_own_name() {
    let (mut tracker, project_id) = tracker_with_project("timey");

    tracker
        .rename_project(project_id, "Timey")
        .expect("rename should succeed");

    assert_eq!(
        tracker
            .project(project_id)
            .map(|project| project.name.as_str()),
        Some("Timey")
    );
}

#[test]
fn rename_project_rejects_name_of_another_project() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    tracker
        .add_project("Helideck")
        .expect("second project should be added");

    assert_eq!(
        tracker.rename_project(project_id, "helideck"),
        Err(TrackerError::DuplicateProjectName("helideck".to_string()))
    );
}

#[test]
fn start_then_pause_records_one_entry() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .start(project_id, Activity::ActiveTasking, minutes_after_nine(0))
        .expect("start should succeed");
    tracker.pause(minutes_after_nine(25));

    assert_eq!(tracker.running(), None);
    assert_eq!(
        tracker.data().entries,
        vec![TimeEntry {
            project_id,
            activity: Activity::ActiveTasking,
            started_at: minutes_after_nine(0),
            ended_at: minutes_after_nine(25),
        }]
    );
}

#[test]
fn switching_activity_closes_previous_segment() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .start(project_id, Activity::ActiveTasking, minutes_after_nine(0))
        .expect("start should succeed");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(10))
        .expect("switch should succeed");

    let running = tracker.running().expect("timer should still be running");
    assert_eq!(running.activity, Activity::AiGenerating);
    assert_eq!(running.started_at, minutes_after_nine(10));
    assert_eq!(tracker.data().entries.len(), 1);
    assert_eq!(tracker.data().entries[0].activity, Activity::ActiveTasking);
    assert_eq!(tracker.data().entries[0].ended_at, minutes_after_nine(10));
}

#[test]
fn starting_running_activity_again_keeps_original_start() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(0))
        .expect("start should succeed");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(5))
        .expect("restart should succeed");

    let running = tracker.running().expect("timer should still be running");
    assert_eq!(running.started_at, minutes_after_nine(0));
    assert!(tracker.data().entries.is_empty());
}

#[test]
fn starting_on_another_project_closes_previous_project_segment() {
    let (mut tracker, first_project) = tracker_with_project("Timey");
    let second_project = tracker
        .add_project("Helideck")
        .expect("second project should be added");

    tracker
        .start(
            first_project,
            Activity::ActiveTasking,
            minutes_after_nine(0),
        )
        .expect("start should succeed");
    tracker
        .start(
            second_project,
            Activity::ActiveTasking,
            minutes_after_nine(30),
        )
        .expect("switch should succeed");

    let running = tracker.running().expect("timer should still be running");
    assert_eq!(running.project_id, second_project);
    assert_eq!(tracker.data().entries.len(), 1);
    assert_eq!(tracker.data().entries[0].project_id, first_project);
}

#[test]
fn pause_without_running_timer_does_nothing() {
    let (mut tracker, _) = tracker_with_project("Timey");

    tracker.pause(minutes_after_nine(0));

    assert!(tracker.data().entries.is_empty());
}

#[test]
fn zero_length_segment_is_not_recorded() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .start(project_id, Activity::ActiveTasking, minutes_after_nine(0))
        .expect("start should succeed");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(0))
        .expect("switch should succeed");

    assert!(tracker.data().entries.is_empty());
}

#[test]
fn start_on_unknown_project_fails() {
    let mut tracker = Tracker::default();

    assert_eq!(
        tracker.start(7, Activity::ActiveTasking, minutes_after_nine(0)),
        Err(TrackerError::UnknownProject(7))
    );
}

#[test]
fn delete_project_removes_its_entries_and_stops_its_timer() {
    let (mut tracker, deleted_project) = tracker_with_project("Timey");
    let kept_project = tracker
        .add_project("Helideck")
        .expect("second project should be added");

    tracker
        .start(kept_project, Activity::ActiveTasking, minutes_after_nine(0))
        .expect("start should succeed");
    tracker
        .start(
            deleted_project,
            Activity::AiGenerating,
            minutes_after_nine(10),
        )
        .expect("switch should succeed");
    tracker
        .delete_project(deleted_project)
        .expect("delete should succeed");

    assert_eq!(tracker.running(), None);
    assert!(tracker.project(deleted_project).is_none());
    assert_eq!(tracker.data().entries.len(), 1);
    assert_eq!(tracker.data().entries[0].project_id, kept_project);
}

#[test]
fn add_milestone_records_trimmed_name_and_time() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .add_milestone(
            project_id,
            "  Login flow working ",
            None,
            minutes_after_nine(40),
        )
        .expect("milestone should be added");

    let milestone = &tracker.data().milestones[0];
    assert_eq!(milestone.name, "Login flow working");
    assert_eq!(milestone.reached_at, minutes_after_nine(40));
    assert_eq!(milestone.project_id, project_id);
}

#[test]
fn blank_milestone_name_is_numbered_per_project() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    let other_project = tracker
        .add_project("Helideck")
        .expect("second project should be added");

    tracker
        .add_milestone(other_project, "", None, minutes_after_nine(0))
        .expect("milestone should be added");
    tracker
        .add_milestone(project_id, "", None, minutes_after_nine(1))
        .expect("milestone should be added");
    tracker
        .add_milestone(project_id, "   ", None, minutes_after_nine(2))
        .expect("milestone should be added");

    let names: Vec<&str> = tracker
        .data()
        .milestones
        .iter()
        .filter(|milestone| milestone.project_id == project_id)
        .map(|milestone| milestone.name.as_str())
        .collect();
    assert_eq!(names, vec!["Milestone 1", "Milestone 2"]);
}

#[test]
fn add_milestone_to_unknown_project_fails() {
    let mut tracker = Tracker::default();

    assert_eq!(
        tracker.add_milestone(3, "Done", None, minutes_after_nine(0)),
        Err(TrackerError::UnknownProject(3))
    );
}

#[test]
fn delete_project_removes_its_milestones() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    tracker
        .add_milestone(project_id, "Done", None, minutes_after_nine(0))
        .expect("milestone should be added");

    tracker
        .delete_project(project_id)
        .expect("delete should succeed");

    assert!(tracker.data().milestones.is_empty());
}

#[test]
fn last_activity_is_the_most_recently_finished_one() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    assert_eq!(tracker.last_activity(project_id), None);

    tracker
        .start(project_id, Activity::ActiveTasking, minutes_after_nine(0))
        .expect("start should succeed");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(5))
        .expect("switch should succeed");
    tracker.pause(minutes_after_nine(9));

    assert_eq!(
        tracker.last_activity(project_id),
        Some(Activity::AiGenerating)
    );
}

#[test]
fn set_project_pay_stores_rate_and_currency() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    let rate = Some(Rate::Hourly {
        cents_per_hour: 4_000,
    });

    tracker
        .set_project_pay(project_id, rate, " £ ")
        .expect("pay should be set");

    let project = tracker.project(project_id).expect("project should exist");
    assert_eq!(project.default_rate, rate);
    assert_eq!(project.currency, "£");
}

#[test]
fn blank_currency_falls_back_to_dollars() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .set_project_pay(project_id, None, "  ")
        .expect("pay should be set");

    let project = tracker.project(project_id).expect("project should exist");
    assert_eq!(project.currency, "$");
}

#[test]
fn set_pay_on_unknown_project_fails() {
    let mut tracker = Tracker::default();

    assert_eq!(
        tracker.set_project_pay(7, None, "$"),
        Err(TrackerError::UnknownProject(7))
    );
}

#[test]
fn add_milestone_keeps_its_pay() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    let pay = MilestonePay {
        rate: Rate::Fixed { cents: 50_000 },
        billed_time: BilledTime::AllTime,
    };

    tracker
        .add_milestone(project_id, "Shipped", Some(pay), minutes_after_nine(0))
        .expect("milestone should be added");

    assert_eq!(tracker.data().milestones[0].pay, Some(pay));
}

#[test]
fn switching_to_ai_generating_from_active_tasking_records_a_turn() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .start(project_id, Activity::ActiveTasking, minutes_after_nine(0))
        .expect("start should succeed");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(5))
        .expect("switch should succeed");

    let turns = &tracker.data().turns;
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].project_id, project_id);
    assert_eq!(turns[0].started_at, minutes_after_nine(5));
}

#[test]
fn starting_ai_generating_from_idle_records_a_turn() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(0))
        .expect("start should succeed");

    assert_eq!(tracker.data().turns.len(), 1);
}

#[test]
fn pressing_ai_generating_while_generating_adds_no_turn() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(0))
        .expect("start should succeed");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(2))
        .expect("repeat start should succeed");

    assert_eq!(tracker.data().turns.len(), 1);
}

#[test]
fn resuming_ai_generating_after_a_pause_continues_the_same_turn() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(0))
        .expect("start should succeed");
    tracker.pause(minutes_after_nine(3));

    tracker
        .resume(project_id, minutes_after_nine(10))
        .expect("resume should succeed");

    let running = tracker.running().expect("timer should be running");
    assert_eq!(running.activity, Activity::AiGenerating);
    assert_eq!(running.started_at, minutes_after_nine(10));
    assert_eq!(tracker.data().turns.len(), 1);
}

#[test]
fn resume_without_history_starts_active_tasking() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .resume(project_id, minutes_after_nine(0))
        .expect("resume should succeed");

    let running = tracker.running().expect("timer should be running");
    assert_eq!(running.activity, Activity::ActiveTasking);
    assert!(tracker.data().turns.is_empty());
}

#[test]
fn delete_project_removes_its_turns() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(0))
        .expect("start should succeed");

    tracker
        .delete_project(project_id)
        .expect("delete should succeed");

    assert!(tracker.data().turns.is_empty());
}

#[test]
fn activity_switch_records_turns_for_main() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(0))
        .expect("start should succeed");

    assert_eq!(tracker.data().turns[0].session_id, MAIN_SESSION_ID);
}

#[test]
fn new_sessions_are_named_and_listed_in_order() {
    let (mut tracker, project_id) = tracker_with_project("Timey");

    let unnamed = tracker
        .add_session(project_id, "  ")
        .expect("session should be added");
    let named = tracker
        .add_session(project_id, " API terminal ")
        .expect("session should be added");

    let sessions = tracker.open_sessions(project_id);
    assert_ne!(unnamed, MAIN_SESSION_ID);
    assert_ne!(unnamed, named);
    assert_eq!(sessions[0].name, "Session 2");
    assert_eq!(sessions[1].name, "API terminal");
}

#[test]
fn prompt_counts_a_turn_even_while_generating() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    let session_id = tracker
        .add_session(project_id, "API terminal")
        .expect("session should be added");
    tracker
        .start(project_id, Activity::AiGenerating, minutes_after_nine(0))
        .expect("start should succeed");

    tracker
        .prompt(project_id, session_id, minutes_after_nine(1))
        .expect("prompt should succeed");
    tracker
        .prompt(project_id, MAIN_SESSION_ID, minutes_after_nine(2))
        .expect("prompt should succeed");

    let sessions: Vec<u64> = tracker
        .data()
        .turns
        .iter()
        .map(|turn| turn.session_id)
        .collect();
    assert_eq!(sessions, vec![MAIN_SESSION_ID, session_id, MAIN_SESSION_ID]);
    let running = tracker.running().expect("timer should be running");
    assert_eq!(running.started_at, minutes_after_nine(0));
}

#[test]
fn prompt_switches_the_timer_to_ai_generating() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    tracker
        .start(project_id, Activity::ActiveTasking, minutes_after_nine(0))
        .expect("start should succeed");

    tracker
        .prompt(project_id, MAIN_SESSION_ID, minutes_after_nine(4))
        .expect("prompt should succeed");

    let running = tracker.running().expect("timer should be running");
    assert_eq!(running.activity, Activity::AiGenerating);
    assert_eq!(tracker.data().turns.len(), 1);
}

#[test]
fn closed_sessions_cannot_be_prompted() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    let session_id = tracker
        .add_session(project_id, "Tests")
        .expect("session should be added");

    tracker
        .close_session(session_id, minutes_after_nine(5))
        .expect("close should succeed");

    assert!(tracker.open_sessions(project_id).is_empty());
    assert_eq!(
        tracker.prompt(project_id, session_id, minutes_after_nine(6)),
        Err(TrackerError::UnknownSession(session_id))
    );
    assert_eq!(
        tracker.close_session(session_id, minutes_after_nine(7)),
        Err(TrackerError::UnknownSession(session_id))
    );
}

#[test]
fn delete_project_removes_its_sessions() {
    let (mut tracker, project_id) = tracker_with_project("Timey");
    tracker
        .add_session(project_id, "Tests")
        .expect("session should be added");

    tracker
        .delete_project(project_id)
        .expect("delete should succeed");

    assert!(tracker.data().sessions.is_empty());
}
