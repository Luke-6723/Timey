//! Modal dialogs: creating a project, its settings, and deleting it.

use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, Modal, RichText,
    Stroke, TextEdit, Ui, Vec2,
};

use super::{
    pay_fields::{self, PayContext, PayFields},
    theme::{
        BORDER_SUBTLE, CONTROL_HEIGHT, DANGER, FONT_SMALL, RADIUS_LG, SPACE_LG, SPACE_MD, SPACE_XL,
        SPACE_XS, SURFACE, popup_shadow,
    },
    widgets::{ButtonColors, secondary, section_heading, small_secondary, with_button_colors},
};
use crate::model::{DEFAULT_CURRENCY, Project, ProjectId};

const DIALOG_WIDTH: f32 = 420.0;
const CURRENCY_FIELD_WIDTH: f32 = 64.0;
const CURRENCY_MAX_CHARACTERS: usize = 4;

pub enum ProjectDialog {
    Create(ProjectForm),
    Edit {
        project_id: ProjectId,
        form: ProjectForm,
    },
    Delete {
        project_id: ProjectId,
        name: String,
    },
    AddSession {
        project_id: ProjectId,
        form: SessionForm,
    },
}

#[derive(Default)]
pub struct SessionForm {
    pub name: String,
    has_requested_focus: bool,
}

pub struct ProjectForm {
    pub name: String,
    pub pay: PayFields,
    pub currency: String,
    error: Option<String>,
    has_requested_focus: bool,
}

impl ProjectForm {
    pub fn blank() -> Self {
        Self {
            name: String::new(),
            pay: PayFields::from_rate(None),
            currency: DEFAULT_CURRENCY.to_string(),
            error: None,
            has_requested_focus: false,
        }
    }

    pub fn for_project(project: &Project) -> Self {
        Self {
            name: project.name.clone(),
            pay: PayFields::from_rate(project.default_rate),
            currency: project.currency.clone(),
            error: None,
            has_requested_focus: false,
        }
    }

    /// Keeps what was typed, shows `error` under the form and puts the cursor back in the name.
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
                    project_form_dialog(ui, "New project", "Create project", form)
                }
                ProjectDialog::Edit { form, .. } => {
                    project_form_dialog(ui, "Project settings", "Save", form)
                }
                ProjectDialog::Delete { name, .. } => delete_dialog(ui, name),
                ProjectDialog::AddSession { form, .. } => session_dialog(ui, form),
            }
        });

    if response.should_close() {
        return FormOutcome::Cancel;
    }

    response.inner
}

fn project_form_dialog(
    ui: &mut Ui,
    heading: &str,
    submit_label: &str,
    form: &mut ProjectForm,
) -> FormOutcome {
    ui.label(section_heading(heading));
    ui.add_space(SPACE_LG);
    ui.label(small_secondary("Name"));
    ui.add_space(SPACE_XS);

    let name_response = ui.add(
        TextEdit::singleline(&mut form.name)
            .hint_text("e.g. Timey")
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(10, 8)),
    );
    if !form.has_requested_focus {
        name_response.request_focus();
        form.has_requested_focus = true;
    }
    let enter_pressed = ui.input(|input| input.key_pressed(Key::Enter));
    let mut pressed_enter_in_field = name_response.lost_focus() && enter_pressed;

    ui.add_space(SPACE_LG);
    ui.label(small_secondary("Default pay for each milestone"));
    ui.add_space(SPACE_XS);
    ui.label(small_secondary(
        "You can change it when you mark a milestone.",
    ));
    ui.add_space(SPACE_MD);
    pressed_enter_in_field |= pay_fields::show(
        ui,
        &mut form.pay,
        &form.currency,
        PayContext::ProjectDefault,
    );

    ui.add_space(SPACE_LG);
    ui.label(small_secondary("Currency"));
    ui.add_space(SPACE_XS);
    ui.horizontal(|ui| {
        let currency_response = ui.add(
            TextEdit::singleline(&mut form.currency)
                .hint_text(DEFAULT_CURRENCY)
                .char_limit(CURRENCY_MAX_CHARACTERS)
                .desired_width(CURRENCY_FIELD_WIDTH)
                .margin(Margin::symmetric(10, 8)),
        );
        pressed_enter_in_field |= currency_response.lost_focus() && enter_pressed;
        ui.label(small_secondary("Shown before amounts, e.g. $, £ or €"));
    });

    if let Some(error) = &form.error {
        ui.add_space(SPACE_MD);
        ui.label(RichText::new(error).size(FONT_SMALL).color(DANGER));
    }

    ui.add_space(SPACE_XL);
    let footer_outcome = form_footer(ui, submit_label, ButtonColors::primary());

    if pressed_enter_in_field {
        return FormOutcome::Submit;
    }

    footer_outcome
}

fn session_dialog(ui: &mut Ui, form: &mut SessionForm) -> FormOutcome {
    ui.label(section_heading("New session"));
    ui.add_space(SPACE_MD);
    ui.label(secondary(
        "A session is one AI conversation, such as a second terminal. Its Prompt button counts turns for it alone.",
    ));
    ui.add_space(SPACE_LG);
    ui.label(small_secondary("Name (optional)"));
    ui.add_space(SPACE_XS);

    let response = ui.add(
        TextEdit::singleline(&mut form.name)
            .hint_text("e.g. API terminal")
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(10, 8)),
    );
    if !form.has_requested_focus {
        response.request_focus();
        form.has_requested_focus = true;
    }
    let pressed_enter = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));

    ui.add_space(SPACE_XL);
    let footer_outcome = form_footer(ui, "Add session", ButtonColors::primary());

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
