use super::theme;
use crate::{
    app::App,
    ui::{master_detail, text_panel_color},
};
use ratatui::{
    layout::{Constraint, Rect},
    style::Style,
    widgets::{Row, Table, TableState},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let (list, detail) = master_detail(area, app.details_open);
    if let Some(area) = list {
        if app.events_list.is_empty() {
            text_panel_color(frame, "Events", "No events recorded.\n\nOpen Service (6) to configure monitoring.\nA scan adds inventory entries without creating observed events.", area, 0, theme::EVENTS);
        } else {
            let rows = app.events_list.iter().map(|event| {
                Row::new(vec![
                    event.timestamp.format("%H:%M:%S").to_string(),
                    event.event_type.to_string(),
                    event.pid.to_string(),
                    event
                        .target_path
                        .as_ref()
                        .unwrap_or(&event.executable_path)
                        .display()
                        .to_string(),
                ])
            });
            let table = Table::new(
                rows,
                [
                    Constraint::Length(9),
                    Constraint::Length(16),
                    Constraint::Length(8),
                    Constraint::Min(12),
                ],
            )
            .header(
                Row::new(["Time (UTC)", "Event", "PID", "Path"])
                    .style(Style::default().fg(theme::EVENTS)),
            )
            .row_highlight_style(theme::selection(theme::EVENTS))
            .highlight_symbol("> ")
            .block(theme::block(
                format!(
                    "Events · {} / {} loaded · {} total",
                    app.selected_event + 1,
                    app.events_list.len(),
                    app.total_events
                ),
                theme::EVENTS,
            ));
            frame.render_stateful_widget(
                table,
                area,
                &mut TableState::default().with_selected(Some(app.selected_event)),
            );
        }
    }
    if let Some(area) = detail {
        if let Some(event) = app.events_list.get(app.selected_event) {
            let text = format!("{}\n{}\n\nPATH\n{}\nDestination: {}\nExecutable: {}\n\nPROCESS\nPID: {}  |  Parent: {}\nUID: {}  |  EUID: {}\nWorking directory: {}\n\nCOLLECTION\nBackend: {}\nConfidence: {}\nObservation: {}\nSession: {}\nID: {}\n\nARGUMENTS\n{}\n\nMETADATA\n{}", event.event_type, event.timestamp,
                event.target_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Not recorded".into()),
                event.destination_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Not recorded".into()), event.executable_path.display(),
                event.pid, event.ppid.map(|pid| pid.to_string()).unwrap_or_else(|| "Unknown".into()), event.uid, event.euid,
                event.working_directory.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Unknown".into()),
                event.backend, event.confidence, event.observation_kind, event.session_id.map(|id| id.to_string()).unwrap_or_else(|| "Unlinked".into()), event.id,
                if event.arguments.is_empty() { "None recorded".into() } else { event.arguments.join(" ") },
                serde_json::to_string_pretty(&event.metadata).unwrap_or_default());
            app.detail_scroll_limit.set(text_panel_color(
                frame,
                "Event details · PgUp/PgDn scroll",
                &text,
                area,
                app.detail_scroll,
                theme::EVENTS,
            ));
        } else {
            text_panel_color(
                frame,
                "Event details",
                "No event selected. Press Esc to return.",
                area,
                0,
                theme::EVENTS,
            );
        }
    }
}
