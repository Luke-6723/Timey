//! The always-visible tracker: project picker, timer, activity switch, pause and milestones.

use chrono::{DateTime, Local, TimeDelta, Utc};
use eframe::egui::{
    self, Align, Button, ComboBox, CornerRadius, FontId, Frame, Key, Layout, Margin, RichText,
    Stroke, TextEdit, Ui, Vec2, containers::menu::MenuButton,
};

use super::{
    TimeyApp,
    dialogs::{FormOutcome, form_footer},
    pay_fields::{self, PayContext},
    theme::{
        ACTIVE_TASKING, AI_GENERATING, BORDER_SUBTLE, CONTROL_HEIGHT, DANGER, FONT_SMALL,
        FONT_TIMER, PRIMARY, RADIUS_LG, SECONDARY_ACTION_HEIGHT, SPACE_LG, SPACE_MD, SPACE_SM,
        SPACE_XS, SURFACE, TEXT_PRIMARY, TEXT_SECONDARY, semibold,
    },
    widgets::{
        ButtonColors, activity_color, activity_half, card, card_with_margin, mono, secondary,
        shortcut_hint, small_secondary, split_bar, status_dot, strong, trailing_row,
        with_button_colors,
    },
};
use crate::{
    model::{Activity, ProjectId, RunningTimer},
    report::{format_decimal_hours, format_duration, project_totals, start_of_today},
};

const MENU_BUTTON_WIDTH: f32 = 48.0;
const SWITCH_HEIGHT: f32 = 106.0;

#[derive(Clone, Copy)]
enum ProjectAction {
    Settings,
    Delete,
}

/// What the big timer shows: the running session, or today's total while paused.
struct TimerDisplay {
    status: String,
    status_color: egui::Color32,
    time: String,
    time_color: egui::Color32,
    caption: String,
}

impl TimeyApp {
    pub(super) fn tracker_panel(&mut self, ui: &mut Ui, now: DateTime<Utc>) {
        self.project_bar(ui);
        ui.add_space(SPACE_LG);

        let Some(project_id) = self.selected_project else {
            self.no_project_card(ui);
            return;
        };

        self.timer_display(ui, project_id, now);
        ui.add_space(SPACE_LG);
        self.activity_switch(ui, project_id, now);
        ui.add_space(SPACE_SM);
        self.pause_and_milestone(ui, project_id, now);

        if self.milestone_form.is_some() {
            ui.add_space(SPACE_MD);
            self.milestone_form_card(ui, project_id, now);
        }

        ui.add_space(SPACE_LG);
        self.today_card(ui, project_id, now);
        ui.add_space(SPACE_LG);
        self.sessions_card(ui, project_id, now);
    }

    fn project_bar(&mut self, ui: &mut Ui) {
        let running = self.tracker.running();
        let new_project_hint = format!(
            "New project ({})",
            ui.ctx().format_shortcut(&super::new_project_shortcut())
        );
        let mut chosen_project = self.selected_project;
        let mut clicked_new_project = false;
        let mut project_action = None;

        // Laid out from the right so the picker takes exactly the width left over.
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(self.selected_project.is_some(), |ui| {
                    let menu_button =
                        Button::new("•••").min_size(Vec2::new(MENU_BUTTON_WIDTH, CONTROL_HEIGHT));
                    MenuButton::from_button(menu_button).ui(ui, |ui| {
                        ui.set_min_width(180.0);
                        if ui.button("Project settings…").clicked() {
                            project_action = Some(ProjectAction::Settings);
                            ui.close();
                        }
                        if ui
                            .button(RichText::new("Delete project…").color(DANGER))
                            .clicked()
                        {
                            project_action = Some(ProjectAction::Delete);
                            ui.close();
                        }
                    });
                });

                clicked_new_project = ui
                    .add_sized([CONTROL_HEIGHT, CONTROL_HEIGHT], Button::new("+"))
                    .on_hover_text(new_project_hint)
                    .clicked();

                ComboBox::from_id_salt("project_picker")
                    .width(ui.available_width())
                    .selected_text(self.selected_project_label(running))
                    .show_ui(ui, |ui| {
                        for project in &self.tracker.data().projects {
                            let label = project_label(&project.name, project.id, running);
                            ui.selectable_value(&mut chosen_project, Some(project.id), label);
                        }
                    });
            });
        });

        if let Some(project_id) =
            chosen_project.filter(|chosen| Some(*chosen) != self.selected_project)
        {
            self.select_project(project_id);
        }

        if clicked_new_project {
            self.open_new_project_dialog();
        }

        let Some(project_id) = self.selected_project else {
            return;
        };
        match project_action {
            Some(ProjectAction::Settings) => self.open_settings_dialog(project_id),
            Some(ProjectAction::Delete) => self.open_delete_dialog(project_id),
            None => {}
        }
    }

    fn selected_project_label(&self, running: Option<RunningTimer>) -> RichText {
        let Some(project_id) = self.selected_project else {
            return secondary("No projects yet");
        };

        project_label(&self.project_name(project_id), project_id, running).family(semibold())
    }

    fn no_project_card(&mut self, ui: &mut Ui) {
        let mut clicked_create = false;

        card(ui, |ui| {
            ui.label(strong("Create a project to start"));
            ui.add_space(SPACE_XS);
            ui.label(secondary(
                "Timey splits each project's time into Active Tasking and AI Generating.",
            ));
            ui.add_space(SPACE_LG);
            let button = Button::new("New project")
                .min_size(Vec2::new(ui.available_width(), CONTROL_HEIGHT));
            clicked_create =
                with_button_colors(ui, ButtonColors::primary(), |ui| ui.add(button)).clicked();
        });

        if clicked_create {
            self.open_new_project_dialog();
        }
    }

    fn timer_display(&self, ui: &mut Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let display = self.timer_display_state(project_id, now);

        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(format!("● {}", display.status))
                    .family(semibold())
                    .color(display.status_color),
            );
            ui.label(
                RichText::new(display.time)
                    .font(FontId::monospace(FONT_TIMER))
                    .color(display.time_color),
            );
            ui.label(small_secondary(&display.caption));
        });
    }

    fn timer_display_state(&self, project_id: ProjectId, now: DateTime<Utc>) -> TimerDisplay {
        let running = self.tracker.running();

        if let Some(timer) = running.filter(|timer| timer.project_id == project_id) {
            let started_at = timer.started_at.with_timezone(&Local).format("%H:%M");
            return TimerDisplay {
                status: timer.activity.label().to_string(),
                status_color: activity_color(timer.activity),
                time: format_duration(timer.elapsed(now)),
                time_color: TEXT_PRIMARY,
                caption: format!("Current session, started {started_at}"),
            };
        }

        let local_now = now.with_timezone(&Local);
        let today_total = project_totals(
            self.tracker.data(),
            project_id,
            Some(start_of_today(&local_now)),
            now,
        )
        .total();
        let caption = match running {
            Some(timer) => format!(
                "Timer is running on {}",
                self.project_name(timer.project_id)
            ),
            None => format!("Tracked today, {} h", format_decimal_hours(today_total)),
        };

        TimerDisplay {
            status: "Paused".to_string(),
            status_color: TEXT_SECONDARY,
            time: format_duration(today_total),
            time_color: TEXT_SECONDARY,
            caption,
        }
    }

    fn activity_switch(&mut self, ui: &mut Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let running_activity = self
            .tracker
            .running()
            .filter(|timer| timer.project_id == project_id)
            .map(|timer| timer.activity);
        let mut clicked_activity = None;

        Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(6))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.columns(2, |columns| {
                    let halves = columns.iter_mut().zip(Activity::ALL).zip(["1", "2"]);
                    for ((column, activity), shortcut) in halves {
                        let size = Vec2::new(column.available_width(), SWITCH_HEIGHT);
                        let is_running = running_activity == Some(activity);
                        if activity_half(column, activity, is_running, shortcut, size).clicked() {
                            clicked_activity = Some(activity);
                        }
                    }
                });
            });

        if let Some(activity) = clicked_activity {
            self.start_activity(project_id, activity, now);
        }
    }

    fn pause_and_milestone(&mut self, ui: &mut Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let pause_label = match self.tracker.running() {
            Some(_) => "Pause",
            None => "Resume",
        };
        let mut clicked_pause = false;
        let mut clicked_milestone = false;

        ui.columns(2, |columns| {
            let size = Vec2::new(columns[0].available_width(), SECONDARY_ACTION_HEIGHT);
            clicked_pause = columns[0]
                .add_sized(
                    size,
                    Button::new(pause_label).shortcut_text(shortcut_hint("Space")),
                )
                .clicked();
            clicked_milestone = columns[1]
                .add_sized(
                    size,
                    Button::new("Milestone").shortcut_text(shortcut_hint("M")),
                )
                .on_hover_text("Mark something you just finished")
                .clicked();
        });

        if clicked_pause {
            self.toggle_pause(project_id, now);
        }

        if clicked_milestone {
            self.open_milestone_form();
        }
    }

    fn milestone_form_card(&mut self, ui: &mut Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let currency = self.project_currency(project_id);
        let Some(form) = self.milestone_form.as_mut() else {
            return;
        };
        let mut outcome = FormOutcome::KeepOpen;
        let is_opening = !form.has_requested_focus;

        let form_card = Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.5, PRIMARY))
            .corner_radius(CornerRadius::same(RADIUS_LG))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(small_secondary("What did you just finish?"));
                ui.add_space(SPACE_XS);
                let response = ui.add(
                    TextEdit::singleline(&mut form.name)
                        .hint_text("e.g. Login flow working")
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(10, 8)),
                );
                if !form.has_requested_focus {
                    response.request_focus();
                    form.has_requested_focus = true;
                }
                if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    outcome = FormOutcome::Submit;
                }
                if ui.input(|input| input.key_pressed(Key::Escape)) {
                    outcome = FormOutcome::Cancel;
                }

                ui.add_space(SPACE_MD);
                if pay_fields::show(ui, &mut form.pay, &currency, PayContext::Milestone) {
                    outcome = FormOutcome::Submit;
                }
                if let Some(error) = &form.error {
                    ui.add_space(SPACE_XS);
                    ui.label(RichText::new(error).size(FONT_SMALL).color(DANGER));
                }

                ui.add_space(SPACE_MD);
                let footer_outcome = form_footer(ui, "Save milestone", ButtonColors::primary());
                if footer_outcome != FormOutcome::KeepOpen {
                    outcome = footer_outcome;
                }
            });

        // The panel scrolls, so bring the whole form, Save button included, into view.
        if is_opening {
            form_card.response.scroll_to_me(Some(Align::Max));
        }

        match outcome {
            FormOutcome::Submit => self.save_milestone(project_id, now),
            FormOutcome::Cancel => self.milestone_form = None,
            FormOutcome::KeepOpen => {}
        }
    }

    fn today_card(&self, ui: &mut Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let local_now = now.with_timezone(&Local);
        let today = project_totals(
            self.tracker.data(),
            project_id,
            Some(start_of_today(&local_now)),
            now,
        );

        card_with_margin(ui, 16, |ui| {
            trailing_row(ui, strong("Today"), small_secondary("this project"));
            ui.add_space(SPACE_SM);
            ui.columns(3, |columns| {
                mini_stat(
                    &mut columns[0],
                    Some(ACTIVE_TASKING),
                    "Active",
                    today.active_tasking,
                );
                mini_stat(
                    &mut columns[1],
                    Some(AI_GENERATING),
                    "AI",
                    today.ai_generating,
                );
                mini_stat(&mut columns[2], None, "Total", today.total());
            });
            ui.add_space(SPACE_SM);
            split_bar(ui, today, ui.available_width(), 8.0);
        });
    }
}

fn mini_stat(ui: &mut Ui, accent: Option<egui::Color32>, label: &str, duration: TimeDelta) {
    ui.horizontal(|ui| {
        if let Some(color) = accent {
            status_dot(ui, color);
        }
        ui.label(small_secondary(label));
    });
    ui.label(mono(&format_duration(duration), 18.0));
    ui.label(small_secondary(&format!(
        "{} h",
        format_decimal_hours(duration)
    )));
}

fn project_label(name: &str, project_id: ProjectId, running: Option<RunningTimer>) -> RichText {
    match running {
        Some(timer) if timer.project_id == project_id => {
            RichText::new(format!("● {name}")).color(activity_color(timer.activity))
        }
        _ => RichText::new(name),
    }
}
