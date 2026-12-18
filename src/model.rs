use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

pub type ProjectId = u64;
pub type SessionId = u64;

/// Every project has a Main session without storing it; extra sessions start at 1.
pub const MAIN_SESSION_ID: SessionId = 0;
pub const MAIN_SESSION_NAME: &str = "Main";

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

pub const DEFAULT_CURRENCY: &str = "$";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    /// What a milestone on this project pays unless the milestone says otherwise.
    #[serde(default)]
    pub default_rate: Option<Rate>,
    /// Shown before amounts, such as "$" or "£". No conversion is done.
    #[serde(default = "default_currency")]
    pub currency: String,
}

/// How a piece of work is paid. Amounts are whole cents (or pence) to avoid rounding drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rate {
    Hourly { cents_per_hour: i64 },
    Fixed { cents: i64 },
}

/// Which tracked time an hourly milestone pays for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BilledTime {
    #[default]
    AllTime,
    ActiveTaskingOnly,
}

impl BilledTime {
    pub const ALL: [BilledTime; 2] = [BilledTime::AllTime, BilledTime::ActiveTaskingOnly];

    pub fn label(self) -> &'static str {
        match self {
            BilledTime::AllTime => "All time",
            BilledTime::ActiveTaskingOnly => "Active Tasking only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MilestonePay {
    pub rate: Rate,
    /// Only used by hourly rates.
    pub billed_time: BilledTime,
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
    #[serde(default)]
    pub pay: Option<MilestonePay>,
}

/// One prompt to the AI. The activity switch records Main turns when AI Generating starts
/// from Active Tasking or from idle; a session's Prompt button records a turn for that session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub project_id: ProjectId,
    pub started_at: DateTime<Utc>,
    #[serde(default)]
    pub session_id: SessionId,
}

/// An extra AI session on a project, such as a second terminal. Closed sessions are kept
/// so past milestones can still name them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: SessionId,
    pub project_id: ProjectId,
    pub name: String,
    #[serde(default)]
    pub closed_at: Option<DateTime<Utc>>,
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
    pub turns: Vec<Turn>,
    pub sessions: Vec<Session>,
    pub next_session_id: SessionId,
}

fn default_currency() -> String {
    DEFAULT_CURRENCY.to_string()
}
