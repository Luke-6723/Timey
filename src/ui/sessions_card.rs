//! The Sessions card: one row per AI session on the project, each with its own Prompt button.

use chrono::{DateTime, Utc};
use eframe::egui::{Align, Button, Label, Layout, Ui, Vec2};

use super::{
    TimeyApp, session_shortcut,
    theme::{SPACE_SM, SPACE_XS},
    widgets::{card_with_margin, shortcut_hint, small_secondary, strong},
};
use crate::{
    model::{MAIN_SESSION_ID, ProjectId, SessionId},
    report::milestone_progress,
};

const ROW_BUTTON_HEIGHT: f32 = 32.0;
const CLOSE_BUTTON_SIZE: f32 = 28.0;

enum SessionAction {
    Add,
    Prompt(SessionId),
    Close(SessionId),
}

impl TimeyApp {
    pub(super) fn sessions_card(&mut self, ui: &mut Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let progress = milestone_progress(self.tracker.data(), project_id, now);
        let rows = self.session_rows(project_id);
        let mut action = None;

        card_with_margin(ui, 14, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let add_button =
                        Button::new("+ Add").min_size(Vec2::new(0.0, ROW_BUTTON_HEIGHT));
                    if ui
                        .add(add_button)
                        .on_hover_text("Add a session, such as a second terminal")
                        .clicked()
                    {
                        action = Some(SessionAction::Add);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(strong("Sessions"));
                    });
                });
            });
            ui.label(small_secondary("Turns since the last milestone"));
            ui.add_space(SPACE_SM);

            for (index, (session_id, name)) in rows.iter().enumerate() {
                if index > 0 {
                    ui.add_space(SPACE_XS);
                }

                let turns = progress
                    .in_progress_session_turns
                    .iter()
                    .find(|session| session.session_id == *session_id)
                    .map_or(0, |session| session.turns);
                let shortcut = session_shortcut(index)
                    .map(|shortcut| ui.ctx().format_shortcut(&shortcut))
                    .unwrap_or_default();

                if let Some(row_action) = session_row(ui, *session_id, name, turns, &shortcut) {
                    action = Some(row_action);
                }
            }
        });

        match action {
            Some(SessionAction::Add) => self.open_add_session_dialog(project_id),
            Some(SessionAction::Prompt(session_id)) => {
                self.prompt_session(project_id, session_id, now)
            }
            Some(SessionAction::Close(session_id)) => self.close_session(session_id, now),
            None => {}
        }
    }
}

fn session_row(
    ui: &mut Ui,
    session_id: SessionId,
    name: &str,
    turns: usize,
    shortcut: &str,
) -> Option<SessionAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Main cannot be closed; keep its space so every Prompt button lines up.
            if session_id == MAIN_SESSION_ID {
                ui.add_space(CLOSE_BUTTON_SIZE + ui.spacing().item_spacing.x);
            }
            if session_id != MAIN_SESSION_ID {
                let close_button = Button::new("×")
                    .frame_when_inactive(false)
                    .min_size(Vec2::splat(CLOSE_BUTTON_SIZE));
                if ui
                    .add(close_button)
                    .on_hover_text("Close session")
                    .clicked()
                {
                    action = Some(SessionAction::Close(session_id));
                }
            }

            let prompt_button = Button::new("Prompt")
                .shortcut_text(shortcut_hint(shortcut))
                .min_size(Vec2::new(0.0, ROW_BUTTON_HEIGHT));
            let prompt_hint = format!("Count a prompt sent in {name}");
            if ui.add(prompt_button).on_hover_text(prompt_hint).clicked() {
                action = Some(SessionAction::Prompt(session_id));
            }

            ui.label(small_secondary(&turn_count(turns)));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(name).truncate());
            });
        });
    });

    action
}

fn turn_count(turns: usize) -> String {
    if turns == 1 {
        return "1 turn".to_string();
    }

    format!("{turns} turns")
}
