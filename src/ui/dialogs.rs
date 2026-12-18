//! Modal dialogs: creating, renaming and deleting a project.

use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, Modal, RichText,
    Stroke, TextEdit, Ui, Vec2,
};

use super::{
    theme::{
        BORDER_SUBTLE, CONTROL_HEIGHT, DANGER, FONT_SMALL, RADIUS_LG, SPACE_LG, SPACE_MD, SPACE_XL,
        SPACE_XS, SURFACE, popup_shadow,
    },
    widgets::{ButtonColors, secondary, section_heading, small_secondary, with_button_colors},
};
use crate::model::ProjectId;

const DIALOG_WIDTH: f32 = 400.0;

pub enum ProjectDialog {
    Create(NameForm),
    Rename {
        project_id: ProjectId,
        form: NameForm,
    },
    Delete {
        project_id: ProjectId,
        name: String,
    },
}

pub struct NameForm {
    pub name: String,
    error: Option<String>,
    has_requested_focus: bool,
}

impl NameForm {
    pub fn new(name: String) -> Self {
        Self {
            name,
            error: None,
            has_requested_focus: false,
        }
    }

    /// Keeps the typed name, shows `error` under the field and puts the cursor back in it.
    pub fn with_error(self, error: String) -> Self {
        Self {
            error: Some(error),
            has_requested_focus: false,
            ..self
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FormOutcome {
    KeepOpen,
    Cancel,
    Submit,
}

/// Draws the dialog. Escape or a click outside it cancels.
pub fn show(context: &egui::Context, dialog: &mut ProjectDialog) -> FormOutcome {
    let frame = Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(RADIUS_LG))
        .inner_margin(Margin::same(24))
        .shadow(popup_shadow());

    let response = Modal::new(Id::unique("timey_dialog"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(160))
        .show(context, |ui| {
            ui.set_width(DIALOG_WIDTH);

            match dialog {
                ProjectDialog::Create(form) => {
                    name_dialog(ui, "New project", "Create project", form)
                }
                ProjectDialog::Rename { form, .. } => {
                    name_dialog(ui, "Rename project", "Save", form)
                }
                ProjectDialog::Delete { name, .. } => delete_dialog(ui, name),
            }
        });

    if response.should_close() {
        return FormOutcome::Cancel;
    }

    response.inner
}

fn name_dialog(ui: &mut Ui, heading: &str, submit_label: &str, form: &mut NameForm) -> FormOutcome {
    ui.label(section_heading(heading));
    ui.add_space(SPACE_LG);
    ui.label(small_secondary("Name"));
    ui.add_space(SPACE_XS);

    let response = ui.add(
        TextEdit::singleline(&mut form.name)
            .hint_text("e.g. Timey")
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(10, 8)),
    );
    if !form.has_requested_focus {
        response.request_focus();
        form.has_requested_focus = true;
    }
    if response.changed() {
        form.error = None;
    }
    let pressed_enter = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));

    if let Some(error) = &form.error {
        ui.add_space(SPACE_XS);
        ui.label(RichText::new(error).size(FONT_SMALL).color(DANGER));
    }

    ui.add_space(SPACE_XL);
    let footer_outcome = form_footer(ui, submit_label, ButtonColors::primary());

    if pressed_enter {
        return FormOutcome::Submit;
    }

    footer_outcome
}

fn delete_dialog(ui: &mut Ui, name: &str) -> FormOutcome {
    ui.label(section_heading("Delete project?"));
    ui.add_space(SPACE_MD);
    ui.label(secondary(&format!(
        "\"{name}\" and all of its tracked time and milestones will be deleted. This cannot be undone."
    )));
    ui.add_space(SPACE_XL);

    form_footer(ui, "Delete project", ButtonColors::danger())
}

/// Cancel on the left, the main action on the right, as on Windows and macOS.
pub fn form_footer(ui: &mut Ui, submit_label: &str, submit_colors: ButtonColors) -> FormOutcome {
    let mut outcome = FormOutcome::KeepOpen;

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let submit_button = Button::new(submit_label).min_size(Vec2::new(0.0, CONTROL_HEIGHT));
            if with_button_colors(ui, submit_colors, |ui| ui.add(submit_button)).clicked() {
                outcome = FormOutcome::Submit;
            }

            let cancel_button = Button::new("Cancel").min_size(Vec2::new(0.0, CONTROL_HEIGHT));
            if ui.add(cancel_button).clicked() {
                outcome = FormOutcome::Cancel;
            }
        });
    });

    outcome
}
