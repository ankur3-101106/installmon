use super::theme;
use crate::{app::App, ui::text_panel_color};
use installmon_database::BinaryStatus;
use installmon_platform::ServiceState;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(1)])
        .split(area);
    let cards = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ])
        .split(rows[0]);
    let missing = app
        .software_list
        .iter()
        .filter(|sw| sw.binary_status() == BinaryStatus::Missing)
        .count();
    text_panel_color(
        frame,
        "Inventory",
        &format!("{} tracked\n{} missing", app.software_list.len(), missing),
        cards[0],
        0,
        theme::OVERVIEW,
    );
    text_panel_color(
        frame,
        "Sessions",
        &format!("{} recorded", app.total_sessions),
        cards[1],
        0,
        theme::OVERVIEW,
    );
    text_panel_color(
        frame,
        "Events",
        &format!("{} recorded", app.total_events),
        cards[2],
        0,
        theme::OVERVIEW,
    );
    let next = if missing > 0 {
        "Open Software (2), press f for missing entries, then m to manage one."
    } else if app.software_list.is_empty() {
        "Open Software (2) and press s to discover executables."
    } else {
        "Open Software (2) to search the inventory or inspect an entry."
    };
    let running = app.service_status.state == ServiceState::Running;
    let collectors = if running {
        app.service_status
            .heartbeat
            .as_ref()
            .map(|hb| hb.active_backends.join(", "))
            .unwrap_or_else(|| "not reported".into())
    } else {
        "monitoring is not running".into()
    };
    let text = format!("NEXT STEP\n{}\n\nMONITORING\n{}  |  Reported collectors: {}\nControls: Service (6). Findings: Health (5).", next,
        if running { "Running" } else { "Inactive" }, collectors);
    app.detail_scroll_limit.set(text_panel_color(
        frame,
        "Overview",
        &text,
        rows[1],
        app.detail_scroll,
        theme::OVERVIEW,
    ));
}
