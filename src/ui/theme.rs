//! Design tokens and the egui style built from them.
//!
//! Follows Material's dark theme guidance (a #121212 base, lighter surfaces for
//! depth, off-white text, desaturated accents) and WCAG 2.2 AA: body text is at
//! least 4.5:1 against its surface and control borders at least 3:1.

use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Margin, Shadow, Stroke, Style,
    TextStyle, Theme, Vec2, Visuals,
    style::{Spacing, WidgetVisuals},
};

use super::fonts;

pub const BACKGROUND: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x19, 0x1A, 0x1D);
pub const SURFACE: Color32 = Color32::from_rgb(0x20, 0x21, 0x25);
pub const SURFACE_RAISED: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x31);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x34, 0x36, 0x3C);
pub const SURFACE_PRESSED: Color32 = Color32::from_rgb(0x3C, 0x3F, 0x46);
pub const INPUT_BACKGROUND: Color32 = Color32::from_rgb(0x16, 0x17, 0x19);
pub const SELECTED_FILL: Color32 = Color32::from_rgb(0x26, 0x34, 0x4D);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x2F, 0x31, 0x37);
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(0x64, 0x68, 0x6F);
pub const BORDER_HOVER: Color32 = Color32::from_rgb(0x84, 0x88, 0x90);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xE8, 0xE9, 0xEC);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xA6, 0xA9, 0xB1);

pub const ACTIVE_TASKING: Color32 = Color32::from_rgb(0x5C, 0xC8, 0xAE);
pub const ON_ACTIVE_TASKING: Color32 = Color32::from_rgb(0x08, 0x24, 0x1D);
pub const AI_GENERATING: Color32 = Color32::from_rgb(0xAE, 0x9C, 0xF5);
pub const ON_AI_GENERATING: Color32 = Color32::from_rgb(0x1C, 0x12, 0x3D);
pub const PRIMARY: Color32 = Color32::from_rgb(0x8A, 0xB4, 0xF8);
pub const ON_PRIMARY: Color32 = Color32::from_rgb(0x0A, 0x1E, 0x40);
pub const DANGER: Color32 = Color32::from_rgb(0xF2, 0x8B, 0x82);
pub const DANGER_FILL: Color32 = Color32::from_rgb(0xA8, 0x32, 0x2D);
pub const SUCCESS: Color32 = Color32::from_rgb(0x81, 0xC9, 0x95);
pub const WARNING: Color32 = Color32::from_rgb(0xF5, 0xC2, 0x6B);

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;

pub const RADIUS_MD: u8 = 10;
pub const RADIUS_LG: u8 = 14;

pub const FONT_SMALL: f32 = 13.0;
pub const FONT_BODY: f32 = 15.0;
pub const FONT_SECTION: f32 = 18.0;
pub const FONT_TIMER: f32 = 60.0;

/// Fluent's standard target is 40px; WCAG 2.2 asks for at least 24px.
pub const CONTROL_HEIGHT: f32 = 36.0;
pub const SECONDARY_ACTION_HEIGHT: f32 = 44.0;

pub fn semibold() -> FontFamily {
    FontFamily::Name(fonts::SEMIBOLD_FAMILY.into())
}

pub fn apply(context: &egui::Context) {
    context.set_theme(egui::ThemePreference::Dark);
    context.set_fonts(fonts::definitions());
    context.style_mut_of(Theme::Dark, configure_style);
}

pub fn popup_shadow() -> Shadow {
    Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(130),
    }
}

fn configure_style(style: &mut Style) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(FONT_SMALL)),
        (TextStyle::Body, FontId::proportional(FONT_BODY)),
        (TextStyle::Button, FontId::proportional(FONT_BODY)),
        (TextStyle::Heading, FontId::new(FONT_SECTION, semibold())),
        (TextStyle::Monospace, FontId::monospace(FONT_BODY)),
    ]
    .into();
    style.interaction.selectable_labels = false;

    configure_spacing(&mut style.spacing);
    configure_visuals(&mut style.visuals);
}

fn configure_spacing(spacing: &mut Spacing) {
    spacing.item_spacing = Vec2::new(SPACE_SM, SPACE_SM);
    spacing.button_padding = Vec2::new(SPACE_LG, SPACE_SM);
    spacing.interact_size = Vec2::new(40.0, CONTROL_HEIGHT);
    spacing.menu_margin = Margin::same(8);
    spacing.window_margin = Margin::same(24);
}

fn configure_visuals(visuals: &mut Visuals) {
    visuals.dark_mode = true;
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(TEXT_SECONDARY);
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = SURFACE;
    visuals.window_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_LG);
    visuals.window_shadow = Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(150),
    };
    visuals.popup_shadow = popup_shadow();
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_MD);
    visuals.extreme_bg_color = INPUT_BACKGROUND;
    visuals.faint_bg_color = SURFACE;
    visuals.hyperlink_color = PRIMARY;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = DANGER;
    visuals.selection.bg_fill = SELECTED_FILL;
    visuals.selection.stroke = Stroke::new(1.5, PRIMARY);
    visuals.interact_cursor = Some(CursorIcon::PointingHand);
    visuals.indent_has_left_vline = false;

    let widgets = &mut visuals.widgets;
    widgets.noninteractive = widget_visuals(SURFACE, Stroke::new(1.0, BORDER_SUBTLE));
    widgets.inactive = widget_visuals(SURFACE_RAISED, Stroke::new(1.0, BORDER_CONTROL));
    widgets.hovered = widget_visuals(SURFACE_HOVER, Stroke::new(1.0, BORDER_HOVER));
    widgets.active = widget_visuals(SURFACE_PRESSED, focus_ring());
    widgets.open = widget_visuals(SURFACE_HOVER, Stroke::new(1.0, BORDER_CONTROL));
}

/// egui draws focused widgets with the "active" visuals, so this is also the focus indicator.
pub fn focus_ring() -> Stroke {
    Stroke::new(2.0, PRIMARY)
}

fn widget_visuals(fill: Color32, border: Stroke) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: border,
        corner_radius: CornerRadius::same(RADIUS_MD),
        fg_stroke: Stroke::new(1.0, TEXT_PRIMARY),
        expansion: 0.0,
    }
}
