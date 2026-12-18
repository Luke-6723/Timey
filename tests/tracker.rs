use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use timey::model::{Activity, TimeEntry};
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
