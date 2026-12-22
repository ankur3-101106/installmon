//! Background service actions and their confirmation menu.
use super::{App, ServiceCommand, ServiceDialog};
use crossterm::event::KeyCode;
use installmon_platform::service::{
    disable_service, enable_service, install_and_start_service, restart_service,
    spawn_standalone_daemon, start_service, stop_service, uninstall_service, ServiceState,
};

impl App {
    pub fn setup_service(&mut self) {
        let is_system = self.is_system;
        match install_and_start_service(is_system) {
            Ok(msg) => self.set_success(msg),
            Err(e) => self.set_error(format!("Setup failed: {}", e)),
        }
        let _ = self.refresh();
    }

    pub fn toggle_service(&mut self) {
        let is_system = self.is_system;
        if self.service_status.state == ServiceState::Running {
            match stop_service(is_system) {
                Ok(msg) => self.set_success(msg),
                Err(e) => self.set_error(format!("Stop failed: {}", e)),
            }
        } else {
            match start_service(is_system) {
                Ok(msg) => self.set_success(msg),
                Err(e) => self.set_error(format!("Start failed: {}", e)),
            }
        }
        let _ = self.refresh();
    }

    pub fn restart_service(&mut self) {
        let is_system = self.is_system;
        match restart_service(is_system) {
            Ok(msg) => self.set_success(msg),
            Err(e) => self.set_error(format!("Restart failed: {}", e)),
        }
        let _ = self.refresh();
    }

    pub fn toggle_autostart(&mut self) {
        let is_system = self.is_system;
        if self.service_status.is_enabled {
            match disable_service(is_system) {
                Ok(msg) => self.set_success(msg),
                Err(e) => self.set_error(format!("Disable failed: {}", e)),
            }
        } else {
            match enable_service(is_system) {
                Ok(msg) => self.set_success(msg),
                Err(e) => self.set_error(format!("Enable failed: {}", e)),
            }
        }
        let _ = self.refresh();
    }

    pub fn spawn_standalone(&mut self) {
        let is_system = self.is_system;
        match spawn_standalone_daemon(is_system) {
            Ok(pid) => self.set_success(format!(
                "Standalone background daemon spawned (PID: {})",
                pid
            )),
            Err(e) => self.set_error(format!("Spawn failed: {}", e)),
        }
        let _ = self.refresh();
    }

    pub fn uninstall_service(&mut self) {
        let is_system = self.is_system;
        match uninstall_service(is_system) {
            Ok(msg) => self.set_success(msg),
            Err(e) => self.set_error(format!("Uninstall failed: {}", e)),
        }
        let _ = self.refresh();
    }

    fn run_service_command(&mut self, command: ServiceCommand) {
        if self.service_status.state == ServiceState::Running
            && matches!(command, ServiceCommand::Setup | ServiceCommand::Standalone)
        {
            self.set_warning("Monitoring is already running. Stop it before setting up or starting another daemon.");
            return;
        }
        match command {
            ServiceCommand::Setup => self.setup_service(),
            ServiceCommand::Toggle => self.toggle_service(),
            ServiceCommand::Restart => self.restart_service(),
            ServiceCommand::Autostart => self.toggle_autostart(),
            ServiceCommand::Standalone => self.spawn_standalone(),
            ServiceCommand::Uninstall => self.uninstall_service(),
        }
    }

    pub(super) fn handle_service_key(&mut self, code: KeyCode, dialog: ServiceDialog) {
        match dialog {
            ServiceDialog::Choose(mut selected) => {
                match code {
                    KeyCode::Esc | KeyCode::Char('q') => return,
                    KeyCode::Down | KeyCode::Char('j') => {
                        selected = (selected + 1).min(ServiceCommand::ALL.len() - 1)
                    }
                    KeyCode::Up | KeyCode::Char('k') => selected = selected.saturating_sub(1),
                    KeyCode::Home | KeyCode::Char('g') => selected = 0,
                    KeyCode::End | KeyCode::Char('G') => selected = ServiceCommand::ALL.len() - 1,
                    KeyCode::Enter => {
                        self.selected_service = selected;
                        let command = ServiceCommand::ALL[selected];
                        self.service_dialog = Some(ServiceDialog::Confirm(command));
                        return;
                    }
                    _ => {}
                }
                self.service_dialog = Some(ServiceDialog::Choose(selected));
            }
            ServiceDialog::Confirm(command) => match code {
                KeyCode::Char('y') => self.run_service_command(command),
                KeyCode::Char('n') | KeyCode::Esc | KeyCode::Char('q') => {
                    self.service_dialog = None
                }
                _ => self.service_dialog = Some(ServiceDialog::Confirm(command)),
            },
        }
    }
}
