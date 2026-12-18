//! The pay inputs shared by project settings and the milestone form.

use eframe::egui::{Key, Margin, TextEdit, Ui};

use super::{
    theme::{SPACE_SM, SPACE_XS},
    widgets::{secondary, segmented, small_secondary},
};
use crate::{
    model::{BilledTime, MilestonePay, Rate},
    money::{AmountError, format_amount_for_editing, parse_amount},
};

const AMOUNT_FIELD_WIDTH: f32 = 110.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PayKind {
    Hourly,
    Fixed,
    NoPay,
}

const PAY_KIND_OPTIONS: [(PayKind, &str); 3] = [
    (PayKind::Hourly, "Hourly"),
    (PayKind::Fixed, "Fixed price"),
    (PayKind::NoPay, "No pay"),
];

/// Where the fields are shown. Only a milestone asks which time an hourly rate pays for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PayContext {
    ProjectDefault,
    Milestone,
}

pub struct PayFields {
    pub kind: PayKind,
    pub amount: String,
    pub billed_time: BilledTime,
}

impl PayFields {
    pub fn from_rate(rate: Option<Rate>) -> Self {
        let (kind, amount) = match rate {
            Some(Rate::Hourly { cents_per_hour }) => {
                (PayKind::Hourly, format_amount_for_editing(cents_per_hour))
            }
            Some(Rate::Fixed { cents }) => (PayKind::Fixed, format_amount_for_editing(cents)),
            None => (PayKind::NoPay, String::new()),
        };

        Self {
            kind,
            amount,
            billed_time: BilledTime::default(),
        }
    }

    pub fn rate(&self) -> Result<Option<Rate>, AmountError> {
        match self.kind {
            PayKind::NoPay => Ok(None),
            PayKind::Hourly => Ok(Some(Rate::Hourly {
                cents_per_hour: parse_amount(&self.amount)?,
            })),
            PayKind::Fixed => Ok(Some(Rate::Fixed {
                cents: parse_amount(&self.amount)?,
            })),
        }
    }

    pub fn milestone_pay(&self) -> Result<Option<MilestonePay>, AmountError> {
        let rate = self.rate()?;

        Ok(rate.map(|rate| MilestonePay {
            rate,
            billed_time: self.billed_time,
        }))
    }
}

/// Draws the pay inputs. Returns true when Enter was pressed in the amount field.
pub fn show(ui: &mut Ui, fields: &mut PayFields, currency: &str, context: PayContext) -> bool {
    // Project settings already has a heading for this, so only the milestone form labels it.
    if context == PayContext::Milestone {
        ui.label(small_secondary("Pay"));
        ui.add_space(SPACE_XS);
    }
    segmented(ui, &mut fields.kind, &PAY_KIND_OPTIONS);
    if fields.kind == PayKind::NoPay {
        return false;
    }

    ui.add_space(SPACE_SM);
    let pressed_enter = ui
        .horizontal(|ui| {
            ui.label(secondary(currency));
            let response = ui.add(
                TextEdit::singleline(&mut fields.amount)
                    .hint_text(amount_hint(fields.kind))
                    .desired_width(AMOUNT_FIELD_WIDTH)
                    .margin(Margin::symmetric(10, 8)),
            );
            ui.label(small_secondary(amount_suffix(fields.kind, context)));

            response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
        })
        .inner;

    if fields.kind == PayKind::Hourly && context == PayContext::Milestone {
        let billed_time_options = BilledTime::ALL.map(|option| (option, option.label()));
        ui.add_space(SPACE_SM);
        ui.label(small_secondary("Pay for"));
        ui.add_space(SPACE_XS);
        segmented(ui, &mut fields.billed_time, &billed_time_options);
    }

    pressed_enter
}

fn amount_hint(kind: PayKind) -> &'static str {
    if kind == PayKind::Hourly {
        return "40.00";
    }

    "500.00"
}

fn amount_suffix(kind: PayKind, context: PayContext) -> &'static str {
    if kind == PayKind::Hourly {
        return "per hour";
    }

    if context == PayContext::ProjectDefault {
        return "per milestone";
    }

    "for this milestone"
}
