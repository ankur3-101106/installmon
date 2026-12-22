//! Keyboard routing, selection, paging, and search input.
use super::{App, CurrentTab, InventoryDialog, ServiceCommand, ServiceDialog};
use crossterm::event::KeyCode;

impl App {
    fn navigate(&mut self, down: bool, amount: usize) {
        let len = match self.current_tab {
            CurrentTab::Software => self.visible_software().len(),
            CurrentTab::Sessions => self.sessions_list.len(),
            CurrentTab::Events => self.events_list.len(),
            CurrentTab::Service if !self.details_open => ServiceCommand::ALL.len(),
            _ => {
                self.detail_scroll = if down {
                    self.detail_scroll
                        .saturating_add(amount.min(u16::MAX as usize) as u16)
                        .min(self.detail_scroll_limit.get())
                } else {
                    self.detail_scroll
                        .saturating_sub(amount.min(u16::MAX as usize) as u16)
                };
                return;
            }
        };
        let selected = match self.current_tab {
            CurrentTab::Software => &mut self.selected_software,
            CurrentTab::Sessions => &mut self.selected_session,
            CurrentTab::Events => &mut self.selected_event,
            _ => &mut self.selected_service,
        };
        *selected = if down {
            selected.saturating_add(amount).min(len.saturating_sub(1))
        } else {
            selected.saturating_sub(amount)
        };
        self.detail_scroll = 0;
    }

    pub fn handle_key(&mut self, code: KeyCode) {
        self.detail_scroll = self.detail_scroll.min(self.detail_scroll_limit.get());
        if let Some(dialog) = self.inventory_dialog.take() {
            self.handle_inventory_key(code, dialog);
            return;
        }
        if let Some(dialog) = self.service_dialog.take() {
            self.handle_service_key(code, dialog);
            return;
        }
        if let Some(backup) = self.search_backup.take() {
            match code {
                KeyCode::Esc => self.software_query = backup,
                KeyCode::Enter => {}
                KeyCode::Backspace => {
                    self.software_query.pop();
                    self.search_backup = Some(backup);
                }
                KeyCode::Char(c) => {
                    self.software_query.push(c);
                    self.search_backup = Some(backup);
                }
                _ => self.search_backup = Some(backup),
            }
            self.selected_software = 0;
            self.detail_scroll = 0;
            return;
        }
        if self.showing_help {
            if matches!(
                code,
                KeyCode::Char('?') | KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')
            ) {
                self.showing_help = false;
            }
            return;
        }
        let old_tab = self.current_tab;
        match code {
            KeyCode::Char('?') => self.showing_help = true,
            KeyCode::Tab | KeyCode::Right => self.current_tab = self.current_tab.next(),
            KeyCode::BackTab | KeyCode::Left => self.current_tab = self.current_tab.prev(),
            KeyCode::Char('1') => self.current_tab = CurrentTab::Dashboard,
            KeyCode::Char('2') => self.current_tab = CurrentTab::Software,
            KeyCode::Char('3') => self.current_tab = CurrentTab::Sessions,
            KeyCode::Char('4') => self.current_tab = CurrentTab::Events,
            KeyCode::Char('5') => self.current_tab = CurrentTab::Audit,
            KeyCode::Char('6') => self.current_tab = CurrentTab::Service,
            KeyCode::Char('r') => match self.refresh() {
                Ok(()) => self.set_success("Refreshed inventory, activity, and service status."),
                Err(e) => self.set_error(format!("Refresh failed: {}", e)),
            },
            KeyCode::Char('s') if self.current_tab == CurrentTab::Software => {
                match self.trigger_scan() {
                    Ok(n) => self.set_success(format!(
                        "Scan complete: {} new entries. Existing history kept.",
                        n
                    )),
                    Err(e) => self.set_error(format!("Scan failed: {}", e)),
                }
            }
            KeyCode::Char('/') => {
                if self.current_tab != CurrentTab::Software {
                    self.missing_only = false;
                    self.selected_software = 0;
                }
                self.current_tab = CurrentTab::Software;
                self.search_backup = Some(self.software_query.clone());
            }
            KeyCode::Char('f') if self.current_tab == CurrentTab::Software => {
                self.missing_only = !self.missing_only;
                self.selected_software = 0;
                self.detail_scroll = 0;
            }
            KeyCode::Char('m') if self.current_tab == CurrentTab::Software => {
                if let Some(sw) = self.visible_software().get(self.selected_software) {
                    self.inventory_dialog = Some(InventoryDialog::Choose((*sw).clone()));
                }
            }
            KeyCode::Char('m') if self.current_tab == CurrentTab::Service => {
                self.service_dialog = Some(ServiceDialog::Choose(self.selected_service));
            }
            KeyCode::Enter if self.current_tab == CurrentTab::Service => {
                if self.details_open {
                    self.details_open = false;
                    self.detail_scroll = 0;
                } else {
                    self.service_dialog = Some(ServiceDialog::Confirm(
                        ServiceCommand::ALL[self.selected_service],
                    ));
                }
            }
            KeyCode::Char('v') if self.current_tab == CurrentTab::Service => {
                self.details_open = !self.details_open;
                self.detail_scroll = 0;
            }
            KeyCode::Enter
                if matches!(
                    self.current_tab,
                    CurrentTab::Software | CurrentTab::Sessions | CurrentTab::Events
                ) =>
            {
                self.details_open = !self.details_open;
                self.detail_scroll = 0;
            }
            KeyCode::Esc => {
                if self.details_open {
                    self.details_open = false;
                } else if self.current_tab == CurrentTab::Software {
                    self.software_query.clear();
                    self.missing_only = false;
                    self.selected_software = 0;
                    self.set_status("Search and filters cleared.");
                }
                self.detail_scroll = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => self.navigate(true, 1),
            KeyCode::Up | KeyCode::Char('k') => self.navigate(false, 1),
            KeyCode::PageDown if self.details_open || self.current_tab == CurrentTab::Audit => {
                self.detail_scroll = self
                    .detail_scroll
                    .saturating_add(8)
                    .min(self.detail_scroll_limit.get());
            }
            KeyCode::PageUp if self.details_open || self.current_tab == CurrentTab::Audit => {
                self.detail_scroll = self.detail_scroll.saturating_sub(8);
            }
            KeyCode::PageDown => self.navigate(true, 10),
            KeyCode::PageUp => self.navigate(false, 10),
            KeyCode::Home | KeyCode::Char('g') => {
                self.navigate(false, usize::MAX);
                self.detail_scroll = 0;
            }
            KeyCode::End | KeyCode::Char('G') => self.navigate(true, usize::MAX),
            _ => {}
        }
        if old_tab != self.current_tab {
            self.detail_scroll_limit.set(0);
            self.details_open = false;
            self.detail_scroll = 0;
        }
    }
}
