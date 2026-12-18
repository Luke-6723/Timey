//! The tabbed views beside the tracker: Milestones, Overview and Reports.

use chrono::{DateTime, Local, TimeDelta, Utc};
use eframe::egui::{
    Align, Color32, Frame, Grid, Label, Layout, Margin, RichText, ScrollArea, Stroke, Ui,
};

use super::{
    TimeyApp, View,
    charts::{self, Timeline},
    theme::{
        ACTIVE_TASKING, AI_GENERATING, BORDER_SUBTLE, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS,
        TEXT_PRIMARY, WARNING, semibold,
    },
    widgets::{
        card, flag_icon, mono, period_picker, secondary, section_heading, small_secondary,
        split_bar, status_dot, strong, tab_button, trailing_row,
    },
};
use crate::{
    model::{BilledTime, MAIN_SESSION_ID, MilestonePay, Project, ProjectId, Rate, TrackerData},
    money::format_money,
    report::{
        ActivityTotals, Earnings, MilestoneProgress, MilestoneSummary, SessionTurns,
        billed_duration, earned_between, format_decimal_hours, format_duration, milestone_progress,
        pay_cents, project_has_pay, project_segments_between, project_totals, start_of_today,
        timeline_hours, week_by_day,
    },
};

/// Below this content width, tables drop their per-activity columns.
const NARROW_CONTENT_WIDTH: f32 = 560.0;

impl TimeyApp {
    pub(super) fn views(&mut self, ui: &mut Ui, now: DateTime<Utc>, is_compact: bool) {
        self.tab_bar(ui, is_compact);

        if is_compact {
            ui.add_space(SPACE_LG);
            self.view_content(ui, now);
            return;
        }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::symmetric(32, 24))
                    .show(ui, |ui| self.view_content(ui, now));
            });
    }

    fn tab_bar(&mut self, ui: &mut Ui, is_compact: bool) {
        let side_margin = tab_bar_margin(is_compact);

        Frame::new()
            .inner_margin(Margin::symmetric(side_margin, 0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    for view in View::ALL {
                        if tab_button(ui, view.label(), self.view == view).clicked() {
                            self.view = view;
                        }
                    }
                });
            });

        let line_y = ui.cursor().top();
        ui.painter().hline(
            ui.max_rect().x_range(),
            line_y,
            Stroke::new(1.0, BORDER_SUBTLE),
        );
    }

    fn view_content(&mut self, ui: &mut Ui, now: DateTime<Utc>) {
        if self.view == View::Reports {
            self.reports_view(ui, now);
            return;
        }

        let Some(project_id) = self.selected_project else {
            ui.label(secondary(
                "Create a project to see its milestones and totals.",
            ));
            return;
        };

        match self.view {
            View::Milestones => self.milestones_view(ui, project_id, now),
            View::Overview => self.overview_view(ui, project_id, now),
            View::Reports => self.reports_view(ui, now),
        }
    }

    fn milestones_view(&self, ui: &mut Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let data = self.tracker.data();
        let day_start = start_of_today(&now.with_timezone(&Local));
        let day_end = day_start + TimeDelta::days(1);
        let segments = project_segments_between(data, project_id, day_start, day_end, now);
        let progress = milestone_progress(data, project_id, now);
        let today_milestones: Vec<DateTime<Utc>> = progress
            .reached
            .iter()
            .map(|summary| summary.milestone.reached_at)
            .filter(|reached_at| *reached_at >= day_start && *reached_at < day_end)
            .collect();
        let timeline = Timeline {
            day_start,
            hours: timeline_hours(day_start, &segments, &today_milestones),
            segments: &segments,
            milestones: &today_milestones,
            now,
        };

        card(ui, |ui| {
            let heading = format!("Today on {}", self.project_name(project_id));
            trailing_row(
                ui,
                strong(&heading),
                small_secondary("Flags mark milestones"),
            );
            ui.add_space(SPACE_SM);
            charts::day_timeline(ui, &timeline);
        });
        ui.add_space(SPACE_LG);
        let currency = self.project_currency(project_id);
        let default_rate = self
            .tracker
            .project(project_id)
            .and_then(|project| project.default_rate);
        in_progress_card(ui, &progress, default_rate, &currency, now);
        ui.add_space(SPACE_LG);
        milestone_list(ui, &progress, &currency, now);
    }

    fn overview_view(&mut self, ui: &mut Ui, project_id: ProjectId, now: DateTime<Utc>) {
        let since = self.period.start(&now.with_timezone(&Local));
        let totals = project_totals(self.tracker.data(), project_id, since, now);
        let heading = format!("Totals for {}", self.project_name(project_id));
        let data = self.tracker.data();
        let earnings = project_has_pay(data, project_id)
            .then(|| earned_between(data, project_id, since, now, now));
        let currency = self.project_currency(project_id);

        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                period_picker(ui, &mut self.period);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(section_heading(&heading)).truncate());
                });
            });
        });
        ui.add_space(SPACE_MD);
        totals_tiles(ui, totals, earnings, &currency);
        ui.add_space(SPACE_LG);
        self.all_projects_card(ui, since, now);
    }

    fn all_projects_card(&self, ui: &mut Ui, since: Option<DateTime<Utc>>, now: DateTime<Utc>) {
        let data = self.tracker.data();
        let period_label = self.period.label();

        card(ui, |ui| {
            ui.label(strong(&format!("All projects · {period_label}")));
            ui.add_space(SPACE_SM);
            let is_narrow = ui.available_width() < NARROW_CONTENT_WIDTH;
            let shows_pay = data
                .projects
                .iter()
                .any(|project| project_has_pay(data, project.id));
            let column_count = table_column_count(is_narrow) + usize::from(shows_pay);

            Grid::new("all_projects")
                .num_columns(column_count)
                .spacing([24.0, 10.0])
                .show(ui, |ui| {
                    ui.label(small_secondary("Project"));
                    if !is_narrow {
                        ui.label(small_secondary("Active"));
                        ui.label(small_secondary("AI"));
                    }
                    ui.label(small_secondary("Total"));
                    ui.label(small_secondary("Hours"));
                    if shows_pay {
                        ui.label(small_secondary("Earned"));
                    }
                    ui.end_row();

                    for project in &data.projects {
                        let totals = project_totals(data, project.id, since, now);
                        ui.label(&project.name);
                        if !is_narrow {
                            ui.label(mono(&format_duration(totals.active_tasking), 15.0));
                            ui.label(mono(&format_duration(totals.ai_generating), 15.0));
                        }
                        ui.label(mono(&format_duration(totals.total()), 15.0));
                        ui.label(mono(&format_decimal_hours(totals.total()), 15.0));
                        if shows_pay {
                            ui.label(mono(&project_earned_label(data, project, since, now), 15.0));
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn reports_view(&self, ui: &mut Ui, now: DateTime<Utc>) {
        let local_now = now.with_timezone(&Local);
        let days = week_by_day(self.tracker.data(), &local_now);
        let week_total = days
            .iter()
            .fold(TimeDelta::zero(), |total, day| total + day.totals.total());

        let week_label = format!("This week, {} h", format_decimal_hours(week_total));
        trailing_row(
            ui,
            section_heading("Hours by day · all projects"),
            small_secondary(&week_label),
        );
        ui.add_space(SPACE_MD);

        card(ui, |ui| {
            ui.horizontal(|ui| {
                status_dot(ui, ACTIVE_TASKING);
                ui.label(small_secondary("Active Tasking"));
                ui.add_space(SPACE_MD);
                status_dot(ui, AI_GENERATING);
                ui.label(small_secondary("AI Generating"));
            });
            ui.add_space(SPACE_SM);
            charts::week_chart(ui, &days, local_now.date_naive());
        });
    }
}

fn in_progress_card(
    ui: &mut Ui,
    progress: &MilestoneProgress,
    default_rate: Option<Rate>,
    currency: &str,
    now: DateTime<Utc>,
) {
    let totals = progress.in_progress;
    let (title, since) = match progress.latest() {
        Some(latest) => (
            "Next milestone, in progress",
            format!(
                "Since \u{201C}{}\u{201D} at {}",
                latest.name,
                reached_label(latest.reached_at, now)
            ),
        ),
        None => (
            "First milestone, in progress",
            "Since you started on this project".to_string(),
        ),
    };
    let mut hours = format!("{} h", format_decimal_hours(totals.total()));
    if let Some(rate) = default_rate {
        hours = format!(
            "{hours} · {}",
            in_progress_pay_label(rate, totals, currency)
        );
    }

    card(ui, |ui| {
        trailing_row(
            ui,
            strong(title),
            mono(&format_duration(totals.total()), 22.0),
        );
        trailing_row(ui, small_secondary(&since), small_secondary(&hours));
        ui.add_space(SPACE_SM);
        split_bar(ui, totals, ui.available_width(), 6.0);
        ui.add_space(SPACE_XS);
        ui.label(small_secondary(&format!(
            "{} so far · {}",
            turns_label(progress.in_progress_turns),
            activity_breakdown(totals)
        )));
        if let Some(sessions) = session_breakdown(&progress.in_progress_session_turns) {
            ui.label(small_secondary(&sessions));
        }
    });
}

/// "$30.40 so far" for an hourly default, "$500.00 fixed" for a fixed one.
fn in_progress_pay_label(rate: Rate, totals: ActivityTotals, currency: &str) -> String {
    let pay = MilestonePay {
        rate,
        billed_time: BilledTime::AllTime,
    };
    let amount = format_money(pay_cents(pay, totals), currency);

    match rate {
        Rate::Hourly { .. } => format!("{amount} so far"),
        Rate::Fixed { .. } => format!("{amount} fixed"),
    }
}

fn milestone_list(ui: &mut Ui, progress: &MilestoneProgress, currency: &str, now: DateTime<Utc>) {
    card(ui, |ui| {
        if progress.reached.is_empty() {
            ui.label(secondary(
                "No milestones yet. Press M or click Milestone when you finish something.",
            ));
            return;
        }

        for (index, summary) in progress.reached.iter().enumerate() {
            if index > 0 {
                ui.add_space(SPACE_XS);
                ui.separator();
                ui.add_space(SPACE_XS);
            }
            milestone_row(ui, summary, currency, now);
        }
    });
}

fn milestone_row(ui: &mut Ui, summary: &MilestoneSummary, currency: &str, now: DateTime<Utc>) {
    let took = summary.totals.total();
    let indent = 22.0;

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(mono(&format_duration(took), 15.0));
            if let Some(cents) = summary.pay_cents {
                ui.add_space(SPACE_MD);
                ui.label(
                    RichText::new(format_money(cents, currency))
                        .family(semibold())
                        .color(TEXT_PRIMARY),
                );
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                flag_icon(ui, WARNING);
                ui.add(
                    Label::new(RichText::new(&summary.milestone.name).family(semibold()))
                        .truncate(),
                );
            });
        });
    });

    ui.horizontal(|ui| {
        ui.add_space(indent);
        let mut reached = format!(
            "Reached {}",
            reached_label(summary.milestone.reached_at, now)
        );
        if let Some(pay) = summary.milestone.pay {
            reached = format!("{reached} · {}", pay_detail(pay, summary.totals, currency));
        }
        let hours = format!("{} h", format_decimal_hours(took));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(small_secondary(&hours));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(small_secondary(&reached));
            });
        });
    });

    ui.horizontal(|ui| {
        ui.add_space(indent);
        let breakdown = format!(
            "{} · {}",
            turns_label(summary.turns),
            activity_breakdown(summary.totals)
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(small_secondary(&breakdown));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let bar_width = (ui.available_width() - SPACE_LG).clamp(40.0, 420.0);
                split_bar(ui, summary.totals, bar_width, 6.0);
            });
        });
    });

    if let Some(sessions) = session_breakdown(&summary.session_turns) {
        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.label(small_secondary(&sessions));
        });
    }
}

struct Tile {
    accent: Option<Color32>,
    label: &'static str,
    value: String,
    caption: String,
}

fn totals_tiles(ui: &mut Ui, totals: ActivityTotals, earnings: Option<Earnings>, currency: &str) {
    let (active_share, generating_share) = totals.split_percentages().unwrap_or((0, 0));
    let mut tiles = vec![
        Tile {
            accent: Some(ACTIVE_TASKING),
            label: "Active Tasking",
            value: format_duration(totals.active_tasking),
            caption: share_caption(active_share, totals.active_tasking),
        },
        Tile {
            accent: Some(AI_GENERATING),
            label: "AI Generating",
            value: format_duration(totals.ai_generating),
            caption: share_caption(generating_share, totals.ai_generating),
        },
        Tile {
            accent: None,
            label: "Total",
            value: format_duration(totals.total()),
            caption: format!("{} h", format_decimal_hours(totals.total())),
        },
    ];
    if let Some(earnings) = earnings {
        tiles.push(Tile {
            accent: None,
            label: "Earned",
            value: format_money(earnings.cents, currency),
            caption: paid_milestones_caption(earnings.paid_milestones),
        });
    }

    if ui.available_width() < NARROW_CONTENT_WIDTH {
        for tile in &tiles {
            stat_tile(ui, tile);
            ui.add_space(SPACE_SM);
        }
        return;
    }

    ui.columns(tiles.len(), |columns| {
        for (column, tile) in columns.iter_mut().zip(&tiles) {
            stat_tile(column, tile);
        }
    });
}

fn stat_tile(ui: &mut Ui, tile: &Tile) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            if let Some(color) = tile.accent {
                status_dot(ui, color);
            }
            ui.label(small_secondary(tile.label));
        });
        ui.add(Label::new(mono(&tile.value, 24.0)).truncate());
        ui.label(small_secondary(&tile.caption));
    });
}

/// "Main 5 · API terminal 3", or nothing when every turn was in Main.
fn session_breakdown(session_turns: &[SessionTurns]) -> Option<String> {
    let only_main = session_turns
        .iter()
        .all(|session| session.session_id == MAIN_SESSION_ID);
    if only_main {
        return None;
    }

    let parts: Vec<String> = session_turns
        .iter()
        .map(|session| format!("{} {}", session.name, session.turns))
        .collect();

    Some(format!("Sessions: {}", parts.join(" · ")))
}

fn turns_label(count: usize) -> String {
    if count == 1 {
        return "1 turn".to_string();
    }

    format!("{count} turns")
}

fn paid_milestones_caption(count: usize) -> String {
    if count == 1 {
        return "From 1 paid milestone".to_string();
    }

    format!("From {count} paid milestones")
}

/// "Fixed price", "$40.00/h", or "$40.00/h on 0.67 h Active Tasking".
fn pay_detail(pay: MilestonePay, totals: ActivityTotals, currency: &str) -> String {
    let Rate::Hourly { cents_per_hour } = pay.rate else {
        return "Fixed price".to_string();
    };

    let hourly_rate = format!("{}/h", format_money(cents_per_hour, currency));
    if pay.billed_time == BilledTime::AllTime {
        return hourly_rate;
    }

    let billed_hours = format_decimal_hours(billed_duration(pay.billed_time, totals));
    format!("{hourly_rate} on {billed_hours} h Active Tasking")
}

fn project_earned_label(
    data: &TrackerData,
    project: &Project,
    since: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> String {
    if !project_has_pay(data, project.id) {
        return "-".to_string();
    }

    let earnings = earned_between(data, project.id, since, now, now);
    format_money(earnings.cents, &project.currency)
}

fn share_caption(percent: i64, duration: TimeDelta) -> String {
    format!("{percent}% · {} h", format_decimal_hours(duration))
}

fn activity_breakdown(totals: ActivityTotals) -> String {
    format!(
        "Active {} · AI {}",
        format_duration(totals.active_tasking),
        format_duration(totals.ai_generating)
    )
}

/// "13:52" for today, "Wed 16 Dec, 13:52" for other days.
fn reached_label(reached_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let local_reached = reached_at.with_timezone(&Local);
    let is_today = local_reached.date_naive() == now.with_timezone(&Local).date_naive();
    if is_today {
        return local_reached.format("%H:%M").to_string();
    }

    local_reached.format("%a %d %b, %H:%M").to_string()
}

fn table_column_count(is_narrow: bool) -> usize {
    if is_narrow {
        return 3;
    }

    5
}

fn tab_bar_margin(is_compact: bool) -> i8 {
    if is_compact {
        return 0;
    }

    32
}
