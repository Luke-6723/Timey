//! Small building blocks shared by the screens.

use eframe::egui::{
    Align, Button, Color32, CornerRadius, FontId, Frame, Label, Layout, Margin, Rect, Response,
    RichText, Sense, Stroke, TextFormat, Ui, Vec2, WidgetText, pos2, text::LayoutJob,
};

use super::theme::{
    ACTIVE_TASKING, AI_GENERATING, BORDER_SUBTLE, DANGER_FILL, FONT_SECTION, FONT_SMALL,
    ON_ACTIVE_TASKING, ON_AI_GENERATING, ON_PRIMARY, PRIMARY, RADIUS_LG, RADIUS_MD, SURFACE,
    SURFACE_HOVER, SURFACE_PRESSED, SURFACE_RAISED, TEXT_PRIMARY, TEXT_SECONDARY, focus_ring,
    semibold,
};
use crate::{
    model::Activity,
    report::{ActivityTotals, Period},
};

/// Colours for a button in each interaction state.
#[derive(Clone, Copy)]
pub struct ButtonColors {
    fill: Color32,
    hover_fill: Color32,
    pressed_fill: Color32,
    border: Color32,
    text: Color32,
}

impl ButtonColors {
    pub fn primary() -> Self {
        Self::filled(PRIMARY, ON_PRIMARY)
    }

    pub fn danger() -> Self {
        Self::filled(DANGER_FILL, TEXT_PRIMARY)
    }

    pub fn activity(activity: Activity, is_running: bool) -> Self {
        if is_running {
            return Self::filled(activity_color(activity), on_activity_color(activity));
        }

        Self {
            fill: SURFACE_RAISED,
            hover_fill: SURFACE_HOVER,
            pressed_fill: SURFACE_PRESSED,
            border: SURFACE_RAISED,
            text: TEXT_PRIMARY,
        }
    }

    fn filled(fill: Color32, text: Color32) -> Self {
        Self {
            fill,
            hover_fill: fill.lerp_to_gamma(Color32::WHITE, 0.12),
            pressed_fill: fill.lerp_to_gamma(Color32::BLACK, 0.12),
            border: fill,
            text,
        }
    }
}

pub fn activity_color(activity: Activity) -> Color32 {
    match activity {
        Activity::ActiveTasking => ACTIVE_TASKING,
        Activity::AiGenerating => AI_GENERATING,
    }
}

fn on_activity_color(activity: Activity) -> Color32 {
    match activity {
        Activity::ActiveTasking => ON_ACTIVE_TASKING,
        Activity::AiGenerating => ON_AI_GENERATING,
    }
}

/// Runs `add_button` with button colours overridden, keeping hover, press and focus feedback.
pub fn with_button_colors<R>(
    ui: &mut Ui,
    colors: ButtonColors,
    add_button: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        let border = Stroke::new(1.0, colors.border);

        for (visuals, fill) in [
            (&mut widgets.inactive, colors.fill),
            (&mut widgets.hovered, colors.hover_fill),
        ] {
            visuals.weak_bg_fill = fill;
            visuals.bg_fill = fill;
            visuals.bg_stroke = border;
            visuals.fg_stroke = Stroke::new(1.0, colors.text);
        }

        widgets.active.weak_bg_fill = colors.pressed_fill;
        widgets.active.bg_fill = colors.pressed_fill;
        widgets.active.bg_stroke = focus_ring();
        widgets.active.fg_stroke = Stroke::new(1.0, colors.text);

        add_button(ui)
    })
    .inner
}

/// One half of the big activity switch: the activity name over its shortcut.
pub fn activity_half(
    ui: &mut Ui,
    activity: Activity,
    is_running: bool,
    shortcut: &str,
    size: Vec2,
) -> Response {
    let colors = ButtonColors::activity(activity, is_running);
    let mut label = LayoutJob {
        halign: Align::Center,
        ..Default::default()
    };
    label.append(
        activity.label(),
        0.0,
        TextFormat::simple(FontId::new(17.0, semibold()), colors.text),
    );
    label.append(
        &format!("\nPress {shortcut}"),
        0.0,
        TextFormat::simple(FontId::proportional(FONT_SMALL), colors.text),
    );

    with_button_colors(ui, colors, |ui| ui.add_sized(size, Button::new(label)))
}

pub fn tab_button(ui: &mut Ui, label: &str, is_selected: bool) -> Response {
    let text_color = tab_text_color(is_selected);
    let button = Button::new(RichText::new(label).family(semibold()).color(text_color))
        .frame_when_inactive(false)
        .min_size(Vec2::new(0.0, 44.0));
    let response = ui.add(button);

    if is_selected {
        let underline_y = response.rect.bottom() - 1.0;
        ui.painter().hline(
            response.rect.x_range(),
            underline_y,
            Stroke::new(2.0, PRIMARY),
        );
    }

    response
}

fn tab_text_color(is_selected: bool) -> Color32 {
    if is_selected {
        return TEXT_PRIMARY;
    }

    TEXT_SECONDARY
}

pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    card_with_margin(ui, 20, add_contents)
}

pub fn card_with_margin<R>(ui: &mut Ui, margin: i8, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(RADIUS_LG))
        .inner_margin(Margin::same(margin))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

/// A row with `leading` on the left, cut short if needed, and `trailing` on the right.
pub fn trailing_row(ui: &mut Ui, leading: impl Into<WidgetText>, trailing: impl Into<WidgetText>) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(trailing);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(leading).truncate());
            });
        });
    });
}

pub fn section_heading(text: &str) -> RichText {
    RichText::new(text)
        .size(FONT_SECTION)
        .family(semibold())
        .color(TEXT_PRIMARY)
}

pub fn strong(text: &str) -> RichText {
    RichText::new(text).family(semibold()).color(TEXT_PRIMARY)
}

pub fn secondary(text: &str) -> RichText {
    RichText::new(text).color(TEXT_SECONDARY)
}

pub fn small_secondary(text: &str) -> RichText {
    RichText::new(text).size(FONT_SMALL).color(TEXT_SECONDARY)
}

pub fn mono(text: &str, size: f32) -> RichText {
    RichText::new(text)
        .font(FontId::monospace(size))
        .color(TEXT_PRIMARY)
}

pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5, color);
}

pub fn flag_icon(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
    let pole_x = rect.left() + 3.0;
    let flag = Rect::from_min_max(
        pos2(pole_x, rect.top() + 1.5),
        pos2(rect.right() - 1.0, rect.top() + 8.5),
    );
    let painter = ui.painter();

    painter.line_segment(
        [pos2(pole_x, rect.top() + 1.0), pos2(pole_x, rect.bottom())],
        Stroke::new(1.5, color),
    );
    painter.rect_filled(flag, CornerRadius::same(1), color);
}

/// A bar split in proportion to the time spent in each activity.
pub fn split_bar(ui: &mut Ui, totals: ActivityTotals, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let radius = (height / 2.0) as u8;
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(radius), SURFACE_RAISED);

    let Some((active_percent, _)) = totals.split_percentages() else {
        return;
    };

    let split_x = rect.left() + rect.width() * active_percent as f32 / 100.0;
    let active_rect = Rect::from_min_max(rect.min, pos2(split_x, rect.max.y));
    let generating_rect = Rect::from_min_max(pos2(split_x, rect.min.y), rect.max);
    let left_rounding = CornerRadius {
        nw: radius,
        sw: radius,
        ne: 0,
        se: 0,
    };
    let right_rounding = CornerRadius {
        nw: 0,
        sw: 0,
        ne: radius,
        se: radius,
    };

    painter.rect_filled(active_rect, left_rounding, ACTIVE_TASKING);
    painter.rect_filled(generating_rect, right_rounding, AI_GENERATING);
}

/// A segmented control for choosing the reporting period.
pub fn period_picker(ui: &mut Ui, period: &mut Period) {
    let options = Period::ALL.map(|option| (option, option.label()));
    segmented(ui, period, &options);
}

/// A row of joined buttons where exactly one option is selected.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, selected: &mut T, options: &[(T, &str)]) {
    Frame::new()
        .fill(SURFACE_RAISED)
        .corner_radius(CornerRadius::same(RADIUS_MD))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.spacing_mut().button_padding = Vec2::new(12.0, 4.0);
            ui.spacing_mut().interact_size.y = 30.0;
            ui.style_mut().visuals.widgets.inactive.bg_stroke = Stroke::NONE;
            ui.style_mut().visuals.widgets.inactive.weak_bg_fill = SURFACE_RAISED;

            ui.horizontal(|ui| {
                for (value, label) in in_reading_order(ui, options) {
                    let button = Button::selectable(*selected == *value, *label);
                    if ui.add(button).clicked() {
                        *selected = *value;
                    }
                }
            });
        });
}

/// Inside a right-to-left row the first button added lands on the right, so the
/// options are added in reverse there to still read left to right.
fn in_reading_order<'a, T>(ui: &Ui, options: &'a [(T, &'a str)]) -> Vec<&'a (T, &'a str)> {
    let mut ordered: Vec<_> = options.iter().collect();
    if ui.layout().prefer_right_to_left() {
        ordered.reverse();
    }

    ordered
}

/// Keyboard shortcut text shown at the right of a button.
pub fn shortcut_hint(text: &str) -> RichText {
    RichText::new(text).size(FONT_SMALL).color(TEXT_SECONDARY)
}
