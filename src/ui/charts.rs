//! Painted charts: today's timeline and the hours-by-day bars.

use chrono::{DateTime, Local, NaiveDate, TimeDelta, Utc};
use eframe::egui::{Align2, CornerRadius, FontId, Rect, Sense, Stroke, Ui, Vec2, pos2};

use super::{
    theme::{
        ACTIVE_TASKING, AI_GENERATING, BORDER_SUBTLE, SURFACE_RAISED, TEXT_PRIMARY, TEXT_SECONDARY,
        WARNING, semibold,
    },
    widgets::activity_color,
};
use crate::report::{DayTotals, Segment, format_decimal_hours};

const FLAG_ROOM: f32 = 14.0;
const TRACK_HEIGHT: f32 = 34.0;
const LABEL_GAP: f32 = 6.0;
const LABEL_HEIGHT: f32 = 16.0;
const CHART_HEIGHT: f32 = 200.0;
const VALUE_ROOM: f32 = 20.0;

pub struct Timeline<'a> {
    pub day_start: DateTime<Utc>,
    /// First and last hour after `day_start` to show.
    pub hours: (i64, i64),
    pub segments: &'a [Segment],
    pub milestones: &'a [DateTime<Utc>],
    pub now: DateTime<Utc>,
}

/// Today's sessions as coloured blocks, with a flag at each milestone and a line at now.
pub fn day_timeline(ui: &mut Ui, timeline: &Timeline) {
    let height = FLAG_ROOM + TRACK_HEIGHT + LABEL_GAP + LABEL_HEIGHT;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let track = Rect::from_min_size(
        pos2(rect.left(), rect.top() + FLAG_ROOM),
        Vec2::new(rect.width(), TRACK_HEIGHT),
    );
    let window_start = timeline.day_start + TimeDelta::hours(timeline.hours.0);
    let window_seconds = ((timeline.hours.1 - timeline.hours.0) * 3600).max(1) as f32;
    let x_for = |time: DateTime<Utc>| {
        let fraction = (time - window_start).num_seconds() as f32 / window_seconds;
        track.left() + track.width() * fraction.clamp(0.0, 1.0)
    };
    let painter = ui.painter();

    painter.rect_filled(track, CornerRadius::same(6), SURFACE_RAISED);

    for segment in timeline.segments {
        let left = x_for(segment.started_at);
        let right = x_for(segment.ended_at).max(left + 2.0);
        let block = Rect::from_min_max(pos2(left, track.top()), pos2(right, track.bottom()));
        painter.rect_filled(
            block,
            CornerRadius::same(3),
            activity_color(segment.activity),
        );
    }

    for reached_at in timeline.milestones {
        let x = x_for(*reached_at);
        let flag = Rect::from_min_size(pos2(x + 1.0, rect.top()), Vec2::new(10.0, 8.0));
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, track.bottom() + 4.0)],
            Stroke::new(2.0, WARNING),
        );
        painter.rect_filled(flag, CornerRadius::same(2), WARNING);
    }

    let now_x = x_for(timeline.now);
    painter.line_segment(
        [
            pos2(now_x, track.top() - 5.0),
            pos2(now_x, track.bottom() + 5.0),
        ],
        Stroke::new(2.0, TEXT_PRIMARY),
    );

    let label_top = track.bottom() + LABEL_GAP;
    let (first_hour, last_hour) = timeline.hours;
    for hour in axis_hours(first_hour, last_hour) {
        let time = timeline.day_start + TimeDelta::hours(hour);
        let label = time.with_timezone(&Local).format("%H:%M").to_string();
        painter.text(
            pos2(x_for(time), label_top),
            hour_label_anchor(hour, first_hour, last_hour),
            label,
            FontId::monospace(12.0),
            TEXT_SECONDARY,
        );
    }
}

/// Stacked bars per day: Active Tasking at the bottom, AI Generating on top.
pub fn week_chart(ui: &mut Ui, days: &[DayTotals], today: NaiveDate) {
    let height = VALUE_ROOM + CHART_HEIGHT + LABEL_GAP + LABEL_HEIGHT + 4.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let baseline = rect.top() + VALUE_ROOM + CHART_HEIGHT;
    let column_width = rect.width() / days.len().max(1) as f32;
    let bar_width = (column_width * 0.55).min(44.0);
    let busiest_seconds = days
        .iter()
        .map(|day| day.totals.total().num_seconds())
        .max()
        .unwrap_or(0)
        .max(3600) as f32;
    let painter = ui.painter();

    painter.line_segment(
        [pos2(rect.left(), baseline), pos2(rect.right(), baseline)],
        Stroke::new(1.0, BORDER_SUBTLE),
    );

    for (index, day) in days.iter().enumerate() {
        let center_x = rect.left() + column_width * (index as f32 + 0.5);
        let active_height =
            CHART_HEIGHT * day.totals.active_tasking.num_seconds() as f32 / busiest_seconds;
        let generating_height =
            CHART_HEIGHT * day.totals.ai_generating.num_seconds() as f32 / busiest_seconds;
        let left = center_x - bar_width / 2.0;
        let right = center_x + bar_width / 2.0;
        let active_top = baseline - active_height;
        let bar_top = active_top - generating_height;

        if active_height > 0.0 {
            let rounding = top_rounding(generating_height <= 0.0);
            painter.rect_filled(
                Rect::from_min_max(pos2(left, active_top), pos2(right, baseline)),
                rounding,
                ACTIVE_TASKING,
            );
        }

        if generating_height > 0.0 {
            painter.rect_filled(
                Rect::from_min_max(pos2(left, bar_top - 2.0), pos2(right, active_top - 2.0)),
                top_rounding(true),
                AI_GENERATING,
            );
        }

        painter.text(
            pos2(center_x, bar_top - 6.0),
            Align2::CENTER_BOTTOM,
            format!("{}h", format_decimal_hours(day.totals.total())),
            FontId::monospace(12.0),
            TEXT_SECONDARY,
        );

        let is_today = day.date == today;
        painter.text(
            pos2(center_x, baseline + LABEL_GAP),
            Align2::CENTER_TOP,
            day.date.format("%a").to_string(),
            day_label_font(is_today),
            day_label_color(is_today),
        );
    }
}

/// Evenly spaced hour labels from `first_hour` to `last_hour`, always labelling both ends.
fn axis_hours(first_hour: i64, last_hour: i64) -> Vec<i64> {
    let span = (last_hour - first_hour).max(1);
    let step = [1, 2, 3, 4, 6, 8, 12]
        .into_iter()
        .find(|step| span % step == 0 && span / step <= 6)
        .unwrap_or((span + 3) / 4);
    let mut hours: Vec<i64> = (first_hour..last_hour).step_by(step as usize).collect();

    let crowds_last_label = hours
        .last()
        .is_some_and(|hour| *hour != first_hour && last_hour - hour < step / 2);
    if crowds_last_label {
        hours.pop();
    }
    hours.push(last_hour);

    hours
}

fn hour_label_anchor(hour: i64, first_hour: i64, last_hour: i64) -> Align2 {
    if hour == first_hour {
        return Align2::LEFT_TOP;
    }

    if hour == last_hour {
        return Align2::RIGHT_TOP;
    }

    Align2::CENTER_TOP
}

fn top_rounding(is_top: bool) -> CornerRadius {
    if !is_top {
        return CornerRadius::ZERO;
    }

    CornerRadius {
        nw: 6,
        ne: 6,
        sw: 0,
        se: 0,
    }
}

fn day_label_font(is_today: bool) -> FontId {
    if is_today {
        return FontId::new(13.0, semibold());
    }

    FontId::proportional(13.0)
}

fn day_label_color(is_today: bool) -> eframe::egui::Color32 {
    if is_today {
        return TEXT_PRIMARY;
    }

    TEXT_SECONDARY
}
