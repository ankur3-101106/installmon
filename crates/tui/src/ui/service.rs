use crate::{
    app::{App, ServiceCommand, ServiceDialog},
    ui::{popup, text_panel},
};
use installmon_platform::ServiceState;
use ratatui::{layout::Rect, Frame};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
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
    app.detail_scroll_limit.set(text_panel(
        frame,
        "Service · Enter actions · PgUp/PgDn scroll",
        &(text + &heartbeat),
        area,
        app.detail_scroll,
    ));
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
    text_panel(frame, "Service actions", &text, area, 0);
}
