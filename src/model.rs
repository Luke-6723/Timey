use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

pub type ProjectId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    ActiveTasking,
    AiGenerating,
}

impl Activity {
    pub const ALL: [Activity; 2] = [Activity::ActiveTasking, Activity::AiGenerating];

    pub fn label(self) -> &'static str {
        match self {
            Activity::ActiveTasking => "Active Tasking",
            Activity::AiGenerating => "AI Generating",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeEntry {
    pub project_id: ProjectId,
    pub activity: Activity,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
}

impl TimeEntry {
    pub fn duration(&self) -> TimeDelta {
        self.ended_at - self.started_at
    }
}

/// A point the user marked as done, such as "Login flow working".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Milestone {
    pub project_id: ProjectId,
    pub name: String,
    pub reached_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningTimer {
    pub project_id: ProjectId,
    pub activity: Activity,
    pub started_at: DateTime<Utc>,
}

impl RunningTimer {
    pub fn elapsed(&self, now: DateTime<Utc>) -> TimeDelta {
        if now <= self.started_at {
            return TimeDelta::zero();
        }

        now - self.started_at
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackerData {
    pub projects: Vec<Project>,
    pub entries: Vec<TimeEntry>,
    pub running: Option<RunningTimer>,
    pub next_project_id: ProjectId,
    pub milestones: Vec<Milestone>,
}
