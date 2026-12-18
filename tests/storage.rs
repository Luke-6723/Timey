use std::fs;

use chrono::{DateTime, TimeZone, Utc};
use timey::model::{Activity, Project, RunningTimer, TrackerData};
use timey::storage::Storage;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 18, 9, 0, 0)
        .single()
        .expect("test timestamp should be valid")
}

fn sample_data() -> TrackerData {
    TrackerData {
        projects: vec![Project {
            id: 0,
            name: "Timey".to_string(),
            default_rate: None,
            currency: "$".to_string(),
        }],
        entries: Vec::new(),
        running: Some(RunningTimer {
            project_id: 0,
            activity: Activity::AiGenerating,
            started_at: now(),
        }),
        next_project_id: 1,
        turns: Vec::new(),
        sessions: Vec::new(),
        next_session_id: 1,
        milestones: Vec::new(),
    }
}

#[test]
fn load_without_a_file_returns_empty_data() {
    let folder = tempfile::tempdir().expect("temp folder should be created");
    let storage = Storage::new(folder.path().join("timey.json"));

    let loaded = storage.load(now()).expect("load should succeed");

    assert_eq!(loaded.data, TrackerData::default());
    assert_eq!(loaded.corrupt_backup, None);
}

#[test]
fn saved_data_loads_back_unchanged() {
    let folder = tempfile::tempdir().expect("temp folder should be created");
    let storage = Storage::new(folder.path().join("nested").join("timey.json"));

    storage.save(&sample_data()).expect("save should succeed");
    let loaded = storage.load(now()).expect("load should succeed");

    assert_eq!(loaded.data, sample_data());
}

#[test]
fn unreadable_file_is_moved_aside_and_data_starts_empty() {
    let folder = tempfile::tempdir().expect("temp folder should be created");
    let data_path = folder.path().join("timey.json");
    fs::write(&data_path, "not json").expect("corrupt file should be written");
    let storage = Storage::new(data_path.clone());

    let loaded = storage.load(now()).expect("load should recover");

    let backup_path = loaded
        .corrupt_backup
        .expect("backup path should be reported");
    assert_eq!(loaded.data, TrackerData::default());
    assert!(!data_path.exists());
    assert_eq!(
        fs::read_to_string(backup_path).expect("backup should be readable"),
        "not json"
    );
}

#[test]
fn data_saved_before_pay_existed_still_loads() {
    let folder = tempfile::tempdir().expect("temp dir should be created");
    let path = folder.path().join("timey.json");
    let old_file = r#"{
        "projects": [{ "id": 0, "name": "Timey" }],
        "entries": [],
        "running": null,
        "next_project_id": 1,
        "milestones": [{ "project_id": 0, "name": "Done", "reached_at": "2026-12-18T09:00:00Z" }]
    }"#;
    fs::write(&path, old_file).expect("old file should be written");

    let loaded = Storage::new(path)
        .load(now())
        .expect("old file should load");

    assert_eq!(loaded.data.projects[0].currency, "$");
    assert_eq!(loaded.data.projects[0].default_rate, None);
    assert_eq!(loaded.data.milestones[0].pay, None);
    assert!(loaded.corrupt_backup.is_none());
}
