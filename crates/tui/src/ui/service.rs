use super::theme;
use crate::{
    app::{App, ServiceCommand, ServiceDialog},
    ui::{popup, text_panel_color},
};
use installmon_platform::ServiceState;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Paragraph, Row, Table, TableState},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    if !app.details_open {
        render_actions(frame, app, area);
        return;
    }
    let status = &app.service_status;
    let state = match status.state {
        ServiceState::Running => "Running",
        ServiceState::Stopped => "Stopped",
        ServiceState::NotInstalled => "Not set up",
    };
    let scope = if app.is_system { "System" } else { "User" };
    let text = format!("MONITORING\n{}  |  {} scope\n{}\n\nPress Enter to choose an action. Actions run only after confirmation.\n\nSERVICE\nType: {}\nAutomatic startup: {}\nPID: {}\nUptime: {}\n\nPATHS\nService unit: {}\nDaemon log: {}\nDatabase: {}", state, scope, status.details, status.service_type,
        if status.is_enabled { "enabled" } else { "not enabled" }, status.pid.map(|pid| pid.to_string()).unwrap_or_else(|| "Not reported".into()),
        status.uptime_seconds.map(|seconds| format!("{} seconds", seconds)).unwrap_or_else(|| "Not reported".into()),
        status.unit_path.display(), status.daemon_log_path.display(), app.db.path().map(|p| p.display().to_string()).unwrap_or_else(|| "In memory".into()));
    let heartbeat = if let Some(hb) = &status.heartbeat {
        format!("\n\nLAST DAEMON REPORT\nUpdated: {}\nCollectors: {}\nEvents recorded: {}\nSessions recorded: {}\nWatched roots:\n{}", hb.last_heartbeat,
            hb.active_backends.join(", "), hb.events_recorded, hb.sessions_recorded, hb.monitored_paths.join("\n"))
    } else {
        "\n\nNo daemon heartbeat available. Host capability probes alone do not mean monitoring is running.".into()
    };
    app.detail_scroll_limit.set(text_panel_color(
        frame,
        "Service · Enter actions · PgUp/PgDn scroll",
        &(text + &heartbeat),
        area,
        app.detail_scroll,
        theme::SERVICE,
    ));
}

fn render_actions(frame: &mut Frame, app: &App, area: Rect) {
    let running = app.service_status.state == ServiceState::Running;
    let enabled = app.service_status.is_enabled;
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .split(area);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                if running {
                    "● Running"
                } else {
                    "○ Inactive"
                },
                theme::state(if running { "running" } else { "inactive" }),
            ),
            Span::raw(format!(
                " · Auto-start: {}",
                if enabled { "on" } else { "off" }
            )),
        ]))
        .block(theme::block(
            "Monitoring · v runtime details",
            theme::SERVICE,
        )),
        rows[0],
    );
    let actions = ServiceCommand::ALL
        .iter()
        .enumerate()
        .map(|(index, command)| {
            Row::new(vec![
                format!("{}", index + 1),
                command.label(running, enabled).to_string(),
            ])
            .style(if *command == ServiceCommand::Uninstall {
                Style::default().fg(ratatui::style::Color::Red)
            } else {
                Style::default()
            })
        });
    let table = Table::new(actions, [Constraint::Length(2), Constraint::Min(10)])
        .block(theme::block(
            "Service actions · Enter review",
            theme::SERVICE,
        ))
        .row_highlight_style(theme::selection(theme::SERVICE))
        .highlight_symbol("> ");
    frame.render_stateful_widget(
        table,
        rows[1],
        &mut TableState::default().with_selected(Some(app.selected_service)),
    );
    let description = match ServiceCommand::ALL[app.selected_service] {
        ServiceCommand::Setup => "Create the service setup and start monitoring.",
        ServiceCommand::Toggle if running => "Stop the reported monitoring service.",
        ServiceCommand::Toggle => "Start monitoring using the current scope.",
        ServiceCommand::Restart => "Stop and start the monitoring service.",
        ServiceCommand::Autostart => "Change automatic startup through systemd.",
        ServiceCommand::Standalone => "Launch a detached daemon without a systemd unit.",
        ServiceCommand::Uninstall => "Remove service setup; keep the inventory database.",
    };
    frame.render_widget(
        Paragraph::new(description).style(Style::default().fg(theme::MUTED)),
        rows[2],
    );
}

pub fn render_dialog(frame: &mut Frame, app: &App, dialog: &ServiceDialog) {
    let running = app.service_status.state == ServiceState::Running;
    let enabled = app.service_status.is_enabled;
    let area = popup(frame, 66, 16);
    let text = match dialog {
        ServiceDialog::Choose(selected) => {
            let mut text = format!(
                "Scope: {}\n\n",
                if app.is_system { "system" } else { "user" }
            );
            for (index, command) in ServiceCommand::ALL.iter().enumerate() {
                text.push_str(&format!(
                    "{} {}\n",
                    if index == *selected { ">" } else { " " },
                    command.label(running, enabled)
                ));
            }
            text + "\nj/k or arrows  Select\nEnter  Continue   Esc  Cancel"
        }
        ServiceDialog::Confirm(command) => format!(
            "{}?\n\nScope: {}\n\n{}\n\ny  Confirm    n / Esc  Back",
            command.label(running, enabled),
            if app.is_system { "system" } else { "user" },
            if *command == ServiceCommand::Uninstall {
                "Stops monitoring and removes its service unit.\nThe inventory database is kept."
            } else {
                "This changes the background monitoring service."
            }
        ),
    };
    text_panel_color(frame, "Service actions", &text, area, 0, theme::SERVICE);
}
