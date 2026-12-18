use std::time::Duration;

use chrono::{DateTime, Local, SubsecRound, Utc};
use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, Frame, Grid, Key, Layout, Margin, RichText,
    ScrollArea, Stroke, TextEdit, Vec2,
};

use crate::{
    export::export_csv_file,
    model::{Activity, ProjectId, RunningTimer},
    report::{ActivityTotals, Period, format_duration, project_totals},
    storage::Storage,
    tracker::Tracker,
};

const ACTIVE_TASKING_COLOR: Color32 = Color32::from_rgb(45, 185, 145);
const AI_GENERATING_COLOR: Color32 = Color32::from_rgb(165, 95, 245);
const CARD_COLOR: Color32 = Color32::from_rgb(30, 32, 38);
const IDLE_BUTTON_COLOR: Color32 = Color32::from_rgb(40, 42, 50);
const ERROR_COLOR: Color32 = Color32::from_rgb(240, 110, 110);
const SUCCESS_COLOR: Color32 = Color32::from_rgb(120, 210, 150);
const DANGER_BUTTON_COLOR: Color32 = Color32::from_rgb(150, 45, 45);
const REPAINT_INTERVAL: Duration = Duration::from_millis(250);
const PROJECTS_PANEL_WIDTH: f32 = 220.0;

struct StatusMessage {
    text: String,
    is_error: bool,
}

struct RenameDraft {
    project_id: ProjectId,
    name: String,
}

pub struct TimeyApp {
    tracker: Tracker,
    storage: Storage,
    selected_project: Option<ProjectId>,
    new_project_name: String,
    rename_draft: Option<RenameDraft>,
    pending_delete: Option<ProjectId>,
    summary_period: Period,
    status: Option<StatusMessage>,
}

impl TimeyApp {
    pub fn new(
        context: &egui::Context,
        tracker: Tracker,
        storage: Storage,
        startup_notice: Option<String>,
    ) -> Self {
        context.set_theme(egui::ThemePreference::Dark);

        let selected_project = tracker
            .running()
            .map(|running| running.project_id)
            .or_else(|| tracker.data().projects.first().map(|project| project.id));
        let status = startup_notice.map(|text| StatusMessage {
            text,
            is_error: true,
        });

        Self {
            tracker,
            storage,
            selected_project,
            new_project_name: String::new(),
            rename_draft: None,
            pending_delete: None,
            summary_period: Period::Today,
            status,
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Timey").strong());

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Export CSV").clicked() {
                    self.export_csv();
                }
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let Some(status) = &self.status else {
            return;
        };

        let mut is_dismissed = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&status.text).color(status_color(status.is_error)));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                is_dismissed = ui.small_button("Dismiss").clicked();
            });
        });

        if is_dismissed {
            self.status = None;
        }
    }

    fn projects_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.label(RichText::new("Projects").strong());
        ui.add_space(4.0);

        self.new_project_form(ui);
        ui.separator();

        ScrollArea::vertical().show(ui, |ui| self.project_list(ui));
    }

    fn new_project_form(&mut self, ui: &mut egui::Ui) {
        let mut should_add = false;

        ui.horizontal(|ui| {
            let text_width = ui.available_width() - 44.0;
            let response = ui.add(
                TextEdit::singleline(&mut self.new_project_name)
                    .hint_text("New project")
                    .desired_width(text_width),
            );
            let pressed_enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            let clicked_add = ui.button("Add").clicked();

            should_add = pressed_enter || clicked_add;
        });

        if should_add {
            self.add_project();
        }
    }

    fn project_list(&mut self, ui: &mut egui::Ui) {
        let running = self.tracker.running();
        let mut clicked_project = None;

        for project in &self.tracker.data().projects {
            let is_selected = self.selected_project == Some(project.id);
            let label = project_label(&project.name, project.id, running);

            if ui.selectable_label(is_selected, label).clicked() {
                clicked_project = Some(project.id);
            }
        }

        if let Some(project_id) = clicked_project {
            self.select_project(project_id);
        }
    }

    fn main_panel(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        let Some(project_id) = self.selected_project else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Add a project on the left to start tracking.").weak());
            });
            return;
        };

        ScrollArea::vertical().show(ui, |ui| {
            self.project_heading(ui, project_id);
            ui.add_space(12.0);
            self.timer_card(ui, project_id, now);
            ui.add_space(12.0);
            self.activity_buttons(ui, project_id, now);
            ui.add_space(20.0);
            self.project_totals_table(ui, project_id, now);
            ui.add_space(20.0);
            ui.separator();
            ui.add_space(8.0);
            self.all_projects_summary(ui, now);
        });
    }

    fn project_heading(&mut self, ui: &mut egui::Ui, project_id: ProjectId) {
        let is_renaming = self
            .rename_draft
            .as_ref()
            .is_some_and(|draft| draft.project_id == project_id);
        if is_renaming {
            self.rename_form(ui);
            return;
        }

        if self.pending_delete == Some(project_id) {
            self.delete_confirmation(ui, project_id);
            return;
        }

        let name = self.project_name(project_id);
        ui.horizontal(|ui| {
            ui.heading(RichText::new(&name).size(22.0).strong());

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Delete").clicked() {
                    self.pending_delete = Some(project_id);
                }

                if ui.button("Rename").clicked() {
                    self.rename_draft = Some(RenameDraft {
                        project_id,
                        name: name.clone(),
                    });
                }
            });
        });
    }

    fn rename_form(&mut self, ui: &mut egui::Ui) {
        let mut should_save = false;
        let mut should_cancel = false;

        ui.horizontal(|ui| {
            let Some(draft) = self.rename_draft.as_mut() else {
                return;
            };

            let response = ui.add(TextEdit::singleline(&mut draft.name).desired_width(260.0));
            let pressed_enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            let clicked_save = ui.button("Save").clicked();

            should_save = pressed_enter || clicked_save;
            should_cancel = ui.button("Cancel").clicked();
        });

        if should_save {
            self.save_rename();
            return;
        }

        if should_cancel {
            self.rename_draft = None;
        }
    }

    fn delete_confirmation(&mut self, ui: &mut egui::Ui, project_id: ProjectId) {
        let name = self.project_name(project_id);
        let mut is_confirmed = false;
        let mut is_cancelled = false;

        ui.horizontal(|ui| {
            let question = format!("Delete \"{name}\" and all its tracked time?");
            ui.label(RichText::new(question).color(ERROR_COLOR));

            is_confirmed = ui
                .add(Button::new("Delete").fill(DANGER_BUTTON_COLOR))
                .clicked();
            is_cancelled = ui.button("Cancel").clicked();
        });

        if is_confirmed {
            self.delete_project(project_id);
            return;
        }

        if is_cancelled {
            self.pending_delete = None;
        }
    }

    fn timer_card(&self, ui: &mut egui::Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let running = self.tracker.running();

        Frame::new()
            .fill(CARD_COLOR)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                match running {
                    Some(timer) if timer.project_id == project_id => {
                        running_timer_details(ui, timer, now);
                    }
                    Some(timer) => {
                        let running_name = self.project_name(timer.project_id);
                        paused_details(ui, &format!("Timer is running on {running_name}. Pick an activity to switch here."));
                    }
                    None => paused_details(ui, "Pick an activity below to start the timer."),
                }
            });
    }

    fn activity_buttons(&mut self, ui: &mut egui::Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let running_activity = self
            .tracker
            .running()
            .filter(|running| running.project_id == project_id)
            .map(|running| running.activity);
        let mut clicked_activity = None;

        ui.columns(2, |columns| {
            for (column, activity) in columns.iter_mut().zip(Activity::ALL) {
                let is_active = running_activity == Some(activity);
                let size = [column.available_width(), 64.0];

                if column
                    .add_sized(size, activity_button(activity, is_active))
                    .clicked()
                {
                    clicked_activity = Some(activity);
                }
            }
        });

        ui.add_space(8.0);
        let is_any_timer_running = self.tracker.running().is_some();
        let pause_size = Vec2::new(ui.available_width(), 40.0);
        let clicked_pause = ui
            .add_enabled_ui(is_any_timer_running, |ui| {
                ui.add_sized(pause_size, Button::new(RichText::new("Pause").size(16.0)))
            })
            .inner
            .clicked();

        if let Some(activity) = clicked_activity {
            self.start_activity(project_id, activity, now);
        }

        if clicked_pause {
            self.pause(now);
        }
    }

    fn project_totals_table(&self, ui: &mut egui::Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let local_now = now.with_timezone(&Local);

        ui.label(RichText::new("This project").strong());
        ui.add_space(4.0);

        Grid::new("project_totals")
            .num_columns(4)
            .striped(true)
            .spacing([28.0, 6.0])
            .show(ui, |ui| {
                totals_header(ui, "");

                for period in Period::ALL {
                    let since = period.start(&local_now);
                    let totals = project_totals(self.tracker.data(), project_id, since, now);
                    totals_row(ui, period.label(), totals);
                }
            });
    }

    fn all_projects_summary(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("All projects").strong());

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for period in Period::ALL.into_iter().rev() {
                    ui.selectable_value(&mut self.summary_period, period, period.label());
                }
            });
        });
        ui.add_space(4.0);

        let since = self.summary_period.start(&now.with_timezone(&Local));
        Grid::new("all_project_totals")
            .num_columns(4)
            .striped(true)
            .spacing([28.0, 6.0])
            .show(ui, |ui| {
                totals_header(ui, "Project");

                for project in &self.tracker.data().projects {
                    let totals = project_totals(self.tracker.data(), project.id, since, now);
                    totals_row(ui, &project.name, totals);
                }
            });
    }

    fn select_project(&mut self, project_id: ProjectId) {
        self.selected_project = Some(project_id);
        self.rename_draft = None;
        self.pending_delete = None;
    }

    fn add_project(&mut self) {
        match self.tracker.add_project(&self.new_project_name) {
            Ok(project_id) => {
                self.new_project_name.clear();
                self.select_project(project_id);
                self.persist();
            }
            Err(error) => self.show_error(error.to_string()),
        }
    }

    fn save_rename(&mut self) {
        let Some(draft) = self.rename_draft.take() else {
            return;
        };

        match self.tracker.rename_project(draft.project_id, &draft.name) {
            Ok(()) => self.persist(),
            Err(error) => {
                self.show_error(error.to_string());
                self.rename_draft = Some(draft);
            }
        }
    }

    fn delete_project(&mut self, project_id: ProjectId) {
        let name = self.project_name(project_id);
        self.pending_delete = None;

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

    fn stop_timer_on_exit(&mut self, now: DateTime<Utc>) {
        if self.tracker.running().is_none() {
            return;
        }

        self.pause(now);
    }

    fn export_csv(&mut self) {
        let chosen_path = rfd::FileDialog::new()
            .set_file_name("timey-export.csv")
            .add_filter("CSV", &["csv"])
            .save_file();
        let Some(path) = chosen_path else {
            return;
        };

        match export_csv_file(self.tracker.data(), &path) {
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

    fn show_error(&mut self, text: String) {
        self.status = Some(StatusMessage {
            text,
            is_error: true,
        });
    }

    fn show_success(&mut self, text: String) {
        self.status = Some(StatusMessage {
            text,
            is_error: false,
        });
    }
}

impl eframe::App for TimeyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Whole seconds keep each row's parts adding up to the total shown beside them.
        let now = Utc::now().trunc_subsecs(0);

        if ui.ctx().input(|input| input.viewport().close_requested()) {
            self.stop_timer_on_exit(now);
        }

        egui::Panel::top("header").show(ui, |ui| self.header(ui));

        if self.status.is_some() {
            egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        }

        egui::Panel::left("projects")
            .resizable(false)
            .exact_size(PROJECTS_PANEL_WIDTH)
            .show(ui, |ui| self.projects_panel(ui));

        egui::CentralPanel::default().show(ui, |ui| self.main_panel(ui, now));

        if self.tracker.running().is_some() {
            ui.ctx().request_repaint_after(REPAINT_INTERVAL);
        }
    }
}

fn activity_color(activity: Activity) -> Color32 {
    match activity {
        Activity::ActiveTasking => ACTIVE_TASKING_COLOR,
        Activity::AiGenerating => AI_GENERATING_COLOR,
    }
}

fn status_color(is_error: bool) -> Color32 {
    if is_error {
        return ERROR_COLOR;
    }

    SUCCESS_COLOR
}

fn activity_button(activity: Activity, is_active: bool) -> Button<'static> {
    let color = activity_color(activity);

    if is_active {
        let text = RichText::new(format!("● {}", activity.label()))
            .size(18.0)
            .strong()
            .color(Color32::WHITE);
        return Button::new(text).fill(color);
    }

    let text = RichText::new(activity.label()).size(18.0).color(color);
    Button::new(text)
        .fill(IDLE_BUTTON_COLOR)
        .stroke(Stroke::new(1.5, color))
}

fn project_label(name: &str, project_id: ProjectId, running: Option<RunningTimer>) -> RichText {
    match running {
        Some(timer) if timer.project_id == project_id => {
            RichText::new(format!("● {name}")).color(activity_color(timer.activity))
        }
        _ => RichText::new(name),
    }
}

fn running_timer_details(ui: &mut egui::Ui, timer: RunningTimer, now: DateTime<Utc>) {
    let started_at = timer.started_at.with_timezone(&Local).format("%H:%M");

    ui.label(
        RichText::new(timer.activity.label())
            .size(16.0)
            .strong()
            .color(activity_color(timer.activity)),
    );
    ui.label(
        RichText::new(format_duration(timer.elapsed(now)))
            .size(44.0)
            .monospace(),
    );
    ui.label(RichText::new(format!("Started at {started_at}")).weak());
}

fn paused_details(ui: &mut egui::Ui, hint: &str) {
    ui.label(RichText::new("Paused").size(16.0).strong().weak());
    ui.label(
        RichText::new(format_duration(chrono::TimeDelta::zero()))
            .size(44.0)
            .monospace()
            .weak(),
    );
    ui.label(RichText::new(hint).weak());
}

fn totals_header(ui: &mut egui::Ui, first_column: &str) {
    ui.label(RichText::new(first_column).strong());
    ui.label(
        RichText::new(Activity::ActiveTasking.label())
            .strong()
            .color(ACTIVE_TASKING_COLOR),
    );
    ui.label(
        RichText::new(Activity::AiGenerating.label())
            .strong()
            .color(AI_GENERATING_COLOR),
    );
    ui.label(RichText::new("Total").strong());
    ui.end_row();
}

fn totals_row(ui: &mut egui::Ui, label: &str, totals: ActivityTotals) {
    ui.label(label);
    ui.monospace(format_duration(totals.active_tasking));
    ui.monospace(format_duration(totals.ai_generating));
    ui.monospace(format_duration(totals.total()));
    ui.end_row();
}
