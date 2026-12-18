use chrono::{DateTime, Utc};
use thiserror::Error;

use crate::model::{
    Activity, DEFAULT_CURRENCY, MAIN_SESSION_ID, Milestone, MilestonePay, Project, ProjectId, Rate,
    RunningTimer, Session, SessionId, TimeEntry, TrackerData, Turn,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TrackerError {
    #[error("Project name cannot be empty")]
    EmptyProjectName,
    #[error("A project named \"{0}\" already exists")]
    DuplicateProjectName(String),
    #[error("Project {0} does not exist")]
    UnknownProject(ProjectId),
    #[error("Session {0} does not exist on this project or is closed")]
    UnknownSession(SessionId),
}

#[derive(Debug, Default)]
pub struct Tracker {
    data: TrackerData,
}

impl Tracker {
    pub fn new(data: TrackerData) -> Self {
        Self { data }
    }

    pub fn data(&self) -> &TrackerData {
        &self.data
    }

    pub fn running(&self) -> Option<RunningTimer> {
        self.data.running
    }

    pub fn project(&self, project_id: ProjectId) -> Option<&Project> {
        self.data
            .projects
            .iter()
            .find(|project| project.id == project_id)
    }

    pub fn add_project(&mut self, name: &str) -> Result<ProjectId, TrackerError> {
        let name = self.validated_project_name(name, None)?;
        let project_id = self.data.next_project_id;

        self.data.next_project_id += 1;
        self.data.projects.push(Project {
            id: project_id,
            name,
            default_rate: None,
            currency: DEFAULT_CURRENCY.to_string(),
        });

        Ok(project_id)
    }

    pub fn rename_project(
        &mut self,
        project_id: ProjectId,
        name: &str,
    ) -> Result<(), TrackerError> {
        let name = self.validated_project_name(name, Some(project_id))?;
        let project = self
            .data
            .projects
            .iter_mut()
            .find(|project| project.id == project_id)
            .ok_or(TrackerError::UnknownProject(project_id))?;

        project.name = name;

        Ok(())
    }

    /// Sets what the project's milestones pay by default. A blank currency becomes "$".
    pub fn set_project_pay(
        &mut self,
        project_id: ProjectId,
        default_rate: Option<Rate>,
        currency: &str,
    ) -> Result<(), TrackerError> {
        let project = self
            .data
            .projects
            .iter_mut()
            .find(|project| project.id == project_id)
            .ok_or(TrackerError::UnknownProject(project_id))?;

        let trimmed_currency = currency.trim();
        project.default_rate = default_rate;
        project.currency = DEFAULT_CURRENCY.to_string();
        if !trimmed_currency.is_empty() {
            project.currency = trimmed_currency.to_string();
        }

        Ok(())
    }

    /// Removes the project and all of its time, including a timer running on it.
    pub fn delete_project(&mut self, project_id: ProjectId) -> Result<(), TrackerError> {
        if self.project(project_id).is_none() {
            return Err(TrackerError::UnknownProject(project_id));
        }

        let is_running_on_project = self
            .data
            .running
            .is_some_and(|running| running.project_id == project_id);
        if is_running_on_project {
            self.data.running = None;
        }

        self.data
            .projects
            .retain(|project| project.id != project_id);
        self.data
            .entries
            .retain(|entry| entry.project_id != project_id);
        self.data
            .milestones
            .retain(|milestone| milestone.project_id != project_id);
        self.data.turns.retain(|turn| turn.project_id != project_id);
        self.data
            .sessions
            .retain(|session| session.project_id != project_id);

        Ok(())
    }

    /// Records a milestone reached now. A blank name becomes "Milestone N", so one key press is enough.
    pub fn add_milestone(
        &mut self,
        project_id: ProjectId,
        name: &str,
        pay: Option<MilestonePay>,
        now: DateTime<Utc>,
    ) -> Result<(), TrackerError> {
        if self.project(project_id).is_none() {
            return Err(TrackerError::UnknownProject(project_id));
        }

        let name = self.milestone_name(project_id, name);
        self.data.milestones.push(Milestone {
            project_id,
            name,
            reached_at: now,
            pay,
        });

        Ok(())
    }

    /// The activity of the project's most recent finished entry.
    pub fn last_activity(&self, project_id: ProjectId) -> Option<Activity> {
        self.data
            .entries
            .iter()
            .filter(|entry| entry.project_id == project_id)
            .max_by_key(|entry| entry.ended_at)
            .map(|entry| entry.activity)
    }

    fn is_open_session(&self, project_id: ProjectId, session_id: SessionId) -> bool {
        if session_id == MAIN_SESSION_ID {
            return true;
        }

        self.open_sessions(project_id)
            .iter()
            .any(|session| session.id == session_id)
    }

    fn session_name(&self, project_id: ProjectId, typed_name: &str) -> String {
        let trimmed_name = typed_name.trim();
        if !trimmed_name.is_empty() {
            return trimmed_name.to_string();
        }

        let existing_count = self
            .data
            .sessions
            .iter()
            .filter(|session| session.project_id == project_id)
            .count();

        format!("Session {}", existing_count + 2)
    }

    fn milestone_name(&self, project_id: ProjectId, typed_name: &str) -> String {
        let trimmed_name = typed_name.trim();
        if !trimmed_name.is_empty() {
            return trimmed_name.to_string();
        }

        let existing_count = self
            .data
            .milestones
            .iter()
            .filter(|milestone| milestone.project_id == project_id)
            .count();

        format!("Milestone {}", existing_count + 1)
    }

    /// Starts timing `activity` on the project, closing whatever segment was running before.
    /// Starting AI Generating from anything else counts as a new turn.
    pub fn start(
        &mut self,
        project_id: ProjectId,
        activity: Activity,
        now: DateTime<Utc>,
    ) -> Result<(), TrackerError> {
        let has_started = self.begin(project_id, activity, now)?;
        if has_started && activity == Activity::AiGenerating {
            self.data.turns.push(Turn {
                project_id,
                started_at: now,
                session_id: MAIN_SESSION_ID,
            });
        }

        Ok(())
    }

    /// Records a prompt sent in one session, even while AI is already generating, and makes
    /// sure the timer is on AI Generating.
    pub fn prompt(
        &mut self,
        project_id: ProjectId,
        session_id: SessionId,
        now: DateTime<Utc>,
    ) -> Result<(), TrackerError> {
        if self.project(project_id).is_none() {
            return Err(TrackerError::UnknownProject(project_id));
        }

        if !self.is_open_session(project_id, session_id) {
            return Err(TrackerError::UnknownSession(session_id));
        }

        self.begin(project_id, Activity::AiGenerating, now)?;
        self.data.turns.push(Turn {
            project_id,
            started_at: now,
            session_id,
        });

        Ok(())
    }

    /// Adds a session to the project. A blank name becomes "Session N", counting Main as 1.
    pub fn add_session(
        &mut self,
        project_id: ProjectId,
        name: &str,
    ) -> Result<SessionId, TrackerError> {
        if self.project(project_id).is_none() {
            return Err(TrackerError::UnknownProject(project_id));
        }

        let session_id = self.data.next_session_id.max(MAIN_SESSION_ID + 1);
        let name = self.session_name(project_id, name);
        self.data.next_session_id = session_id + 1;
        self.data.sessions.push(Session {
            id: session_id,
            project_id,
            name,
            closed_at: None,
        });

        Ok(session_id)
    }

    /// Hides the session from the tracker. Its turns stay with the milestones they belong to.
    pub fn close_session(
        &mut self,
        session_id: SessionId,
        now: DateTime<Utc>,
    ) -> Result<(), TrackerError> {
        let session = self
            .data
            .sessions
            .iter_mut()
            .find(|session| session.id == session_id && session.closed_at.is_none())
            .ok_or(TrackerError::UnknownSession(session_id))?;

        session.closed_at = Some(now);

        Ok(())
    }

    /// The project's sessions that are not closed, oldest first. Main is not included.
    pub fn open_sessions(&self, project_id: ProjectId) -> Vec<&Session> {
        self.data
            .sessions
            .iter()
            .filter(|session| session.project_id == project_id && session.closed_at.is_none())
            .collect()
    }

    /// Carries on with the project's last activity after a pause. Resuming AI Generating
    /// continues the same turn rather than starting a new one.
    pub fn resume(
        &mut self,
        project_id: ProjectId,
        now: DateTime<Utc>,
    ) -> Result<(), TrackerError> {
        let activity = self
            .last_activity(project_id)
            .unwrap_or(Activity::ActiveTasking);

        self.begin(project_id, activity, now).map(|_| ())
    }

    pub fn pause(&mut self, now: DateTime<Utc>) {
        let Some(running) = self.data.running.take() else {
            return;
        };

        if now <= running.started_at {
            return;
        }

        self.data.entries.push(TimeEntry {
            project_id: running.project_id,
            activity: running.activity,
            started_at: running.started_at,
            ended_at: now,
        });
    }

    /// Returns whether a new segment started; false when that activity was already running.
    fn begin(
        &mut self,
        project_id: ProjectId,
        activity: Activity,
        now: DateTime<Utc>,
    ) -> Result<bool, TrackerError> {
        if self.project(project_id).is_none() {
            return Err(TrackerError::UnknownProject(project_id));
        }

        let is_already_running = self.data.running.is_some_and(|running| {
            running.project_id == project_id && running.activity == activity
        });
        if is_already_running {
            return Ok(false);
        }

        self.pause(now);
        self.data.running = Some(RunningTimer {
            project_id,
            activity,
            started_at: now,
        });

        Ok(true)
    }

    fn validated_project_name(
        &self,
        name: &str,
        renaming_project: Option<ProjectId>,
    ) -> Result<String, TrackerError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(TrackerError::EmptyProjectName);
        }

        let lowercase_name = trimmed_name.to_lowercase();
        let is_taken = self.data.projects.iter().any(|project| {
            Some(project.id) != renaming_project && project.name.to_lowercase() == lowercase_name
        });
        if is_taken {
            return Err(TrackerError::DuplicateProjectName(trimmed_name.to_string()));
        }

        Ok(trimmed_name.to_string())
    }
}
