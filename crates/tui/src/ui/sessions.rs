use crate::{
    app::App,
    ui::{master_detail, panel, text_panel, ACCENT, SELECTED},
};
use ratatui::{
    layout::{Constraint, Rect},
    style::Style,
    widgets::{Row, Table, TableState},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let (list, details) = master_detail(area, app.details_open);
    if let Some(area) = list {
        if app.sessions_list.is_empty() {
            text_panel(frame, "Sessions", "No installation sessions recorded.\n\nA directory scan discovers executables; it does not create installation history.\nOpen Service (6) to configure monitoring.", area, 0);
        } else {
            let rows = app.sessions_list.iter().map(|session| {
                Row::new(vec![
                    session.started_at.format("%m-%d %H:%M").to_string(),
                    session.status.clone(),
                    session.scope.to_string(),
                    session
                        .initiating_command
                        .clone()
                        .unwrap_or_else(|| "Unknown command".into()),
                ])
            });
            let table = Table::new(
                rows,
                [
                    Constraint::Length(12),
                    Constraint::Length(12),
                    Constraint::Length(7),
                    Constraint::Min(12),
                ],
            )
            .header(
                Row::new(["Started", "Status", "Scope", "Command"])
                    .style(Style::default().fg(ACCENT)),
            )
            .row_highlight_style(SELECTED)
            .highlight_symbol("> ")
            .block(panel(format!(
                "Sessions · {} / {} loaded · {} total",
                app.selected_session + 1,
                app.sessions_list.len(),
                app.total_sessions
            )));
            frame.render_stateful_widget(
                table,
                area,
                &mut TableState::default().with_selected(Some(app.selected_session)),
            );
        }
    }
    if let Some(area) = details {
        if let Some(session) = app.sessions_list.get(app.selected_session) {
            let artifacts = match app.db.get_artifacts_for_session(session.id) {
                Ok(items) if items.is_empty() => "None recorded.".into(),
                Ok(items) => items
                    .iter()
                    .map(|a| format!("{} ({})", a.path.display(), a.file_type))
                    .collect::<Vec<_>>()
                    .join("\n"),
                Err(error) => format!("Could not load artifacts: {}", error),
            };
            let evidence = match app.db.get_evidence_for_session(session.id) {
                Ok(items) if items.is_empty() => "None recorded.".into(),
                Ok(items) => items
                    .iter()
                    .map(|e| format!("{}: {} ({})", e.category, e.description, e.confidence))
                    .collect::<Vec<_>>()
                    .join("\n"),
                Err(error) => format!("Could not load evidence: {}", error),
            };
            let text = format!("Status: {}  |  Scope: {}\nStarted: {}\nCompleted: {}\n\nCOMMAND\n{}\n\nCLASSIFICATION\n{}  |  Confidence: {}\nInstaller: {}\nRoot PID: {}\nID: {}\n\nARTIFACTS\n{}\n\nEVIDENCE\n{}\n\nMETADATA\n{}", session.status, session.scope, session.started_at,
                session.completed_at.map(|time| time.to_string()).unwrap_or_else(|| "Not recorded".into()),
                session.initiating_command.as_deref().unwrap_or("Unknown"), session.classification, session.confidence,
                session.installer_identity.as_deref().unwrap_or("Unknown"), session.root_pid.map(|pid| pid.to_string()).unwrap_or_else(|| "Unknown".into()), session.id,
                artifacts, evidence, serde_json::to_string_pretty(&session.metadata).unwrap_or_default());
            app.detail_scroll_limit.set(text_panel(
                frame,
                "Session details · PgUp/PgDn scroll",
                &text,
                area,
                app.detail_scroll,
            ));
        } else {
            text_panel(
                frame,
                "Session details",
                "No session selected. Press Esc to return.",
                area,
                0,
            );
        }
    }
}
