//! The desktop window: a tracker panel on the left and tabbed views on the right.
//! Narrow windows stack the two in one scrolling column.

mod charts;
mod dialogs;
mod fonts;
mod pay_fields;
mod sessions_card;
mod theme;
mod tracker_panel;
mod views;
mod widgets;

use std::time::{Duration, Instant};

use chrono::{DateTime, SubsecRound, Utc};
use eframe::egui::{
    self, Align, Align2, Button, CornerRadius, Frame, Id, Key, KeyboardShortcut, Label, Layout,
    Margin, Modifiers, Order, ScrollArea, Stroke, Vec2, containers::menu::MenuButton,
};

use self::{
    dialogs::{FormOutcome, ProjectDialog, ProjectForm, SessionForm},
    pay_fields::PayFields,
    theme::{
        BACKGROUND, CONTROL_HEIGHT, DANGER, RADIUS_MD, SIDEBAR, SPACE_LG, SPACE_SM, SPACE_XL,
        SUCCESS, SURFACE_RAISED, popup_shadow,
    },
    widgets::status_dot,
};
use crate::{
    export::{export_csv_file, export_milestones_csv_file},
    model::{Activity, DEFAULT_CURRENCY, MAIN_SESSION_ID, MAIN_SESSION_NAME, ProjectId, SessionId},
    report::{Period, format_duration},
    storage::Storage,
    tracker::Tracker,
};

const APP_NAME: &str = "Timey";
/// Ctrl+1 to Ctrl+9 press the Prompt button of the session in that row, Main first.
const SESSION_KEYS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];
const TRACKER_PANEL_WIDTH: f32 = 380.0;
const COMPACT_BREAKPOINT: f32 = 760.0;
const TOAST_DURATION: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Milestones,
    Overview,
    Reports,
}

impl View {
    const ALL: [View; 3] = [View::Milestones, View::Overview, View::Reports];

    fn label(self) -> &'static str {
        match self {
            View::Milestones => "Milestones",
            View::Overview => "Overview",
            View::Reports => "Reports",
        }
    }
}

#[derive(Clone, Copy)]
enum Export {
    TimeEntries,
    Milestones,
}

struct Toast {
    text: String,
    is_error: bool,
    expires_at: Option<Instant>,
}

struct MilestoneForm {
    name: String,
    pay: PayFields,
    error: Option<String>,
    has_requested_focus: bool,
}

pub struct TimeyApp {
    tracker: Tracker,
    storage: Storage,
    selected_project: Option<ProjectId>,
    view: View,
    period: Period,
    dialog: Option<ProjectDialog>,
    milestone_form: Option<MilestoneForm>,
    toast: Option<Toast>,
    window_title: String,
}

impl TimeyApp {
    pub fn new(
        context: &egui::Context,
        tracker: Tracker,
        storage: Storage,
        startup_notice: Option<String>,
    ) -> Self {
        theme::apply(context);

        let selected_project = tracker
            .running()
            .map(|running| running.project_id)
            .or_else(|| tracker.data().projects.first().map(|project| project.id));
        let toast = startup_notice.map(|text| Toast {
            text,
            is_error: true,
            expires_at: None,
        });

        Self {
            tracker,
            storage,
            selected_project,
            view: View::Milestones,
            period: Period::Today,
            dialog: None,
            milestone_form: None,
            toast,
            window_title: APP_NAME.to_string(),
        }
    }

    fn wide_layout(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        egui::Panel::left("tracker")
            .resizable(false)
            .exact_size(TRACKER_PANEL_WIDTH)
            .frame(Frame::new().fill(SIDEBAR).inner_margin(Margin::same(16)))
            .show(ui, |ui| {
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    self.export_button(ui, now);
                    ui.add_space(SPACE_SM);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.tracker_panel(ui, now));
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BACKGROUND))
            .show(ui, |ui| self.views(ui, now, false));
    }

    fn compact_layout(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BACKGROUND))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::new().inner_margin(Margin::same(16)).show(ui, |ui| {
                            self.tracker_panel(ui, now);
                            ui.add_space(SPACE_LG);
                            self.export_button(ui, now);
                            ui.add_space(SPACE_XL);
                            self.views(ui, now, true);
                        });
                    });
            });
    }

    fn export_button(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        let button =
            Button::new("Export CSV…").min_size(Vec2::new(ui.available_width(), CONTROL_HEIGHT));
        let mut chosen_export = None;

        MenuButton::from_button(button).ui(ui, |ui| {
            ui.set_min_width(220.0);
            if ui.button("Time entries…").clicked() {
                chosen_export = Some(Export::TimeEntries);
                ui.close();
            }
            if ui.button("Milestones with pay…").clicked() {
                chosen_export = Some(Export::Milestones);
                ui.close();
            }
        });

        match chosen_export {
            Some(Export::TimeEntries) => self.export_time_entries(),
            Some(Export::Milestones) => self.export_milestones(now),
            None => {}
        }
    }

    /// Keys 1, 2, Space, M and Ctrl+N, ignored while typing in a text field or a dialog is open.
    fn handle_shortcuts(&mut self, context: &egui::Context, now: DateTime<Utc>) {
        let is_busy =
            self.dialog.is_some() || self.milestone_form.is_some() || context.text_edit_focused();
        if is_busy {
            return;
        }

        if context.input_mut(|input| input.consume_shortcut(&new_project_shortcut())) {
            self.open_new_project_dialog();
            return;
        }

        let Some(project_id) = self.selected_project else {
            return;
        };

        let session_ids: Vec<SessionId> = self
            .session_rows(project_id)
            .into_iter()
            .map(|(session_id, _)| session_id)
            .collect();
        for (session_id, key) in session_ids.into_iter().zip(SESSION_KEYS) {
            if context.input_mut(|input| input.consume_key(Modifiers::COMMAND, key)) {
                self.prompt_session(project_id, session_id, now);
            }
        }

        let pressed = |key: Key| context.input_mut(|input| input.consume_key(Modifiers::NONE, key));

        if pressed(Key::Num1) {
            self.start_activity(project_id, Activity::ActiveTasking, now);
        }

        if pressed(Key::Num2) {
            self.start_activity(project_id, Activity::AiGenerating, now);
        }

        if pressed(Key::Space) {
            self.toggle_pause(project_id, now);
        }

        if pressed(Key::M) {
            self.open_milestone_form();
        }
    }

    /// The window title carries the running timer, so it shows in the taskbar too.
    fn update_window_title(&mut self, context: &egui::Context, now: DateTime<Utc>) {
        let title = match self.tracker.running() {
            Some(timer) => format!(
                "● {} {} - {APP_NAME}",
                format_duration(timer.elapsed(now)),
                timer.activity.label()
            ),
            None => APP_NAME.to_string(),
        };
        if title == self.window_title {
            return;
        }

        context.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
        self.window_title = title;
    }

    /// Redraws on each new second while timing, and when a toast should disappear.
    fn schedule_repaint(&self, context: &egui::Context) {
        if self.tracker.running().is_some() {
            let millis_into_second = Utc::now().timestamp_subsec_millis().min(999);
            let until_next_second = u64::from(1000 - millis_into_second);
            context.request_repaint_after(Duration::from_millis(until_next_second));
        }

        let toast_expiry = self.toast.as_ref().and_then(|toast| toast.expires_at);
        if let Some(expires_at) = toast_expiry {
            context.request_repaint_after(expires_at.saturating_duration_since(Instant::now()));
        }
    }

    fn select_project(&mut self, project_id: ProjectId) {
        self.selected_project = Some(project_id);
        self.milestone_form = None;
    }

    fn open_new_project_dialog(&mut self) {
        self.dialog = Some(ProjectDialog::Create(ProjectForm::blank()));
    }

    fn open_settings_dialog(&mut self, project_id: ProjectId) {
        let Some(project) = self.tracker.project(project_id) else {
            return;
        };

        let form = ProjectForm::for_project(project);
        self.dialog = Some(ProjectDialog::Edit { project_id, form });
    }

    fn open_delete_dialog(&mut self, project_id: ProjectId) {
        let name = self.project_name(project_id);
        self.dialog = Some(ProjectDialog::Delete { project_id, name });
    }

    fn show_dialog(&mut self, context: &egui::Context) {
        let Some(dialog) = self.dialog.as_mut() else {
            return;
        };

        match dialogs::show(context, dialog) {
            FormOutcome::KeepOpen => {}
            FormOutcome::Cancel => self.dialog = None,
            FormOutcome::Submit => self.submit_dialog(),
        }
    }

    fn submit_dialog(&mut self) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };

        match dialog {
            ProjectDialog::Create(form) => self.create_project(form),
            ProjectDialog::Edit { project_id, form } => {
                self.save_project_settings(project_id, form)
            }
            ProjectDialog::Delete { project_id, name } => self.delete_project(project_id, &name),
            ProjectDialog::AddSession { project_id, form } => {
                self.add_session(project_id, &form.name)
            }
        }
    }

    fn open_add_session_dialog(&mut self, project_id: ProjectId) {
        let form = SessionForm::default();
        self.dialog = Some(ProjectDialog::AddSession { project_id, form });
    }

    fn add_session(&mut self, project_id: ProjectId, name: &str) {
        if let Err(error) = self.tracker.add_session(project_id, name) {
            self.show_error(error.to_string());
            return;
        }

        self.persist();
    }

    fn prompt_session(&mut self, project_id: ProjectId, session_id: SessionId, now: DateTime<Utc>) {
        if let Err(error) = self.tracker.prompt(project_id, session_id, now) {
            self.show_error(error.to_string());
            return;
        }

        self.persist();
    }

    fn close_session(&mut self, session_id: SessionId, now: DateTime<Utc>) {
        if let Err(error) = self.tracker.close_session(session_id, now) {
            self.show_error(error.to_string());
            return;
        }

        self.persist();
    }

    /// Main first, then the project's open sessions, in the order their shortcuts use.
    fn session_rows(&self, project_id: ProjectId) -> Vec<(SessionId, String)> {
        let main = (MAIN_SESSION_ID, MAIN_SESSION_NAME.to_string());
        let others = self
            .tracker
            .open_sessions(project_id)
            .into_iter()
            .map(|session| (session.id, session.name.clone()));

        std::iter::once(main).chain(others).collect()
    }

    /// Checks the pay amount before creating anything, so a typo never leaves a half-made project.
    fn create_project(&mut self, form: ProjectForm) {
        let default_rate = match form.pay.rate() {
            Ok(rate) => rate,
            Err(error) => {
                self.dialog = Some(ProjectDialog::Create(form.with_error(error.to_string())));
                return;
            }
        };

        let project_id = match self.tracker.add_project(&form.name) {
            Ok(project_id) => project_id,
            Err(error) => {
                self.dialog = Some(ProjectDialog::Create(form.with_error(error.to_string())));
                return;
            }
        };

        if let Err(error) = self
            .tracker
            .set_project_pay(project_id, default_rate, &form.currency)
        {
            self.show_error(error.to_string());
        }

        self.select_project(project_id);
        self.persist();
    }

    fn save_project_settings(&mut self, project_id: ProjectId, form: ProjectForm) {
        let default_rate = match form.pay.rate() {
            Ok(rate) => rate,
            Err(error) => {
                let form = form.with_error(error.to_string());
                self.dialog = Some(ProjectDialog::Edit { project_id, form });
                return;
            }
        };

        if let Err(error) = self.tracker.rename_project(project_id, &form.name) {
            let form = form.with_error(error.to_string());
            self.dialog = Some(ProjectDialog::Edit { project_id, form });
            return;
        }

        if let Err(error) = self
            .tracker
            .set_project_pay(project_id, default_rate, &form.currency)
        {
            self.show_error(error.to_string());
        }

        self.persist();
    }

    fn delete_project(&mut self, project_id: ProjectId, name: &str) {
        if let Err(error) = self.tracker.delete_project(project_id) {
            self.show_error(error.to_string());
            return;
        }

        self.selected_project = self
            .tracker
            .data()
            .projects
            .first()
            .map(|project| project.id);
        self.milestone_form = None;
        self.show_success(format!("Deleted {name}"));
        self.persist();
    }

    fn start_activity(&mut self, project_id: ProjectId, activity: Activity, now: DateTime<Utc>) {
        if let Err(error) = self.tracker.start(project_id, activity, now) {
            self.show_error(error.to_string());
            return;
        }

        self.persist();
    }

    fn pause(&mut self, now: DateTime<Utc>) {
        self.tracker.pause(now);
        self.persist();
    }

    /// Pauses whatever is running, or resumes the project's last activity.
    fn toggle_pause(&mut self, project_id: ProjectId, now: DateTime<Utc>) {
        if self.tracker.running().is_some() {
            self.pause(now);
            return;
        }

        if let Err(error) = self.tracker.resume(project_id, now) {
            self.show_error(error.to_string());
            return;
        }

        self.persist();
    }

    fn stop_timer_on_exit(&mut self, now: DateTime<Utc>) {
        if self.tracker.running().is_none() {
            return;
        }

        self.pause(now);
    }

    /// Opens the milestone form with the project's default pay filled in.
    fn open_milestone_form(&mut self) {
        let Some(project) = self
            .selected_project
            .and_then(|project_id| self.tracker.project(project_id))
        else {
            return;
        };

        self.milestone_form = Some(MilestoneForm {
            name: String::new(),
            pay: PayFields::from_rate(project.default_rate),
            error: None,
            has_requested_focus: false,
        });
    }

    fn save_milestone(&mut self, project_id: ProjectId, now: DateTime<Utc>) {
        let Some(form) = self.milestone_form.as_mut() else {
            return;
        };

        let pay = match form.pay.milestone_pay() {
            Ok(pay) => pay,
            Err(error) => {
                form.error = Some(error.to_string());
                return;
            }
        };
        let name = form.name.clone();
        self.milestone_form = None;

        if let Err(error) = self.tracker.add_milestone(project_id, &name, pay, now) {
            self.show_error(error.to_string());
            return;
        }

        self.view = View::Milestones;
        self.persist();
    }

    fn export_time_entries(&mut self) {
        let Some(path) = choose_csv_path("timey-time-entries.csv") else {
            return;
        };

        let result = export_csv_file(self.tracker.data(), &path);
        self.report_export(result, &path);
    }

    fn export_milestones(&mut self, now: DateTime<Utc>) {
        let Some(path) = choose_csv_path("timey-milestones.csv") else {
            return;
        };

        let result = export_milestones_csv_file(self.tracker.data(), &path, now);
        self.report_export(result, &path);
    }

    fn report_export(&mut self, result: Result<(), csv::Error>, path: &std::path::Path) {
        match result {
            Ok(()) => self.show_success(format!("Exported to {}", path.display())),
            Err(error) => self.show_error(format!("Export failed: {error}")),
        }
    }

    fn persist(&mut self) {
        if let Err(error) = self.storage.save(self.tracker.data()) {
            self.show_error(format!("Could not save: {error}"));
        }
    }

    fn project_name(&self, project_id: ProjectId) -> String {
        self.tracker
            .project(project_id)
            .map(|project| project.name.clone())
            .unwrap_or_default()
    }

    fn project_currency(&self, project_id: ProjectId) -> String {
        self.tracker
            .project(project_id)
            .map(|project| project.currency.clone())
            .unwrap_or_else(|| DEFAULT_CURRENCY.to_string())
    }

    fn show_error(&mut self, text: String) {
        self.toast = Some(Toast {
            text,
            is_error: true,
            expires_at: None,
        });
    }

    fn show_success(&mut self, text: String) {
        self.toast = Some(Toast {
            text,
            is_error: false,
            expires_at: Some(Instant::now() + TOAST_DURATION),
        });
    }

    fn expire_toast(&mut self) {
        let has_expired = self
            .toast
            .as_ref()
            .and_then(|toast| toast.expires_at)
            .is_some_and(|expires_at| expires_at <= Instant::now());
        if has_expired {
            self.toast = None;
        }
    }

    /// Success messages fade on their own; errors stay until dismissed.
    fn show_toast(&mut self, context: &egui::Context) {
        let Some(toast) = &self.toast else {
            return;
        };

        let accent = toast_color(toast.is_error);
        let mut is_dismissed = false;
        egui::Area::new(Id::unique("toast"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-SPACE_XL, -SPACE_XL))
            .order(Order::Foreground)
            .show(context, |ui| {
                Frame::new()
                    .fill(SURFACE_RAISED)
                    .stroke(Stroke::new(1.0, accent))
                    .corner_radius(CornerRadius::same(RADIUS_MD))
                    .inner_margin(Margin::symmetric(16, 12))
                    .shadow(popup_shadow())
                    .show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.horizontal(|ui| {
                            status_dot(ui, accent);
                            ui.add(Label::new(toast.text.as_str()).wrap());
                            is_dismissed = ui.small_button("Dismiss").clicked();
                        });
                    });
            });

        if is_dismissed {
            self.toast = None;
        }
    }
}

impl eframe::App for TimeyApp {
    /// Runs every frame and also while the window is minimised, so the title keeps ticking.
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        let now = current_time();

        if context.input(|input| input.viewport().close_requested()) {
            self.stop_timer_on_exit(now);
        }

        self.expire_toast();
        self.update_window_title(context, now);
        self.schedule_repaint(context);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let now = current_time();

        self.handle_shortcuts(&context, now);

        if ui.available_width() < COMPACT_BREAKPOINT {
            self.compact_layout(ui, now);
        } else {
            self.wide_layout(ui, now);
        }

        self.show_dialog(&context);
        self.show_toast(&context);
    }
}

/// Whole seconds keep each row's parts adding up to the total shown beside them.
fn current_time() -> DateTime<Utc> {
    Utc::now().trunc_subsecs(0)
}

fn choose_csv_path(suggested_name: &str) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(suggested_name)
        .add_filter("CSV", &["csv"])
        .save_file()
}

fn session_shortcut(row_index: usize) -> Option<KeyboardShortcut> {
    SESSION_KEYS
        .get(row_index)
        .map(|key| KeyboardShortcut::new(Modifiers::COMMAND, *key))
}

fn new_project_shortcut() -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, Key::N)
}

fn toast_color(is_error: bool) -> egui::Color32 {
    if is_error {
        return DANGER;
    }

    SUCCESS
}
