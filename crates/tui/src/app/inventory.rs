//! Inventory discovery, filtering, and management dialogs.
use super::{App, InventoryDialog};
use anyhow::Result;
use chrono::Utc;
use crossterm::event::KeyCode;
use installmon_core::provenance::InstallationScope;
use installmon_database::{BinaryStatus, SoftwareRecord};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

impl App {
    pub fn trigger_scan(&mut self) -> Result<usize> {
        let mut count = 0;
        let mut paths = Vec::new();

        if let Ok(path_var) = env::var("PATH") {
            for p in env::split_paths(&path_var) {
                if p.starts_with("/usr/local")
                    || p.to_string_lossy().contains(".local")
                    || p.to_string_lossy().contains(".cargo")
                {
                    paths.push(p);
                }
            }
        }

        if paths.is_empty() {
            paths.push(PathBuf::from("/usr/local/bin"));
            if let Ok(home) = env::var("HOME") {
                let home_p = PathBuf::from(home);
                paths.push(home_p.join(".local/bin"));
                paths.push(home_p.join(".cargo/bin"));
            }
        }

        for dir in paths {
            if !dir.exists() || !dir.is_dir() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if is_executable(&path) {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        if !name.is_empty() && self.db.get_software_by_name(&name)?.is_none() {
                            let is_system = path.starts_with("/usr") || path.starts_with("/opt");
                            let rec = SoftwareRecord {
                                id: Uuid::new_v4(),
                                name: name.clone(),
                                display_name: Some(name),
                                primary_binary_path: Some(path.clone()),
                                scope: if is_system {
                                    InstallationScope::System
                                } else {
                                    InstallationScope::User
                                },
                                discovered_at: Utc::now(),
                                last_seen_at: Utc::now(),
                                metadata: serde_json::json!({
                                    "discovery_method": "tui_scan",
                                    "source_path": path.to_string_lossy()
                                }),
                            };
                            let _ = self.db.insert_software(&rec);
                            count += 1;
                        }
                    }
                }
            }
        }

        self.refresh()?;
        Ok(count)
    }

    pub(super) fn handle_inventory_key(&mut self, code: KeyCode, dialog: InventoryDialog) {
        match dialog {
            InventoryDialog::Choose(sw) => match code {
                KeyCode::Esc | KeyCode::Char('k') | KeyCode::Char('q') => {
                    self.set_status("Entry kept. History preserved.");
                }
                KeyCode::Char('r') => {
                    self.set_status(format!("{}: {}", sw.name, sw.binary_status()));
                }
                KeyCode::Char('l') if sw.binary_status() == BinaryStatus::Missing => {
                    self.inventory_dialog = Some(InventoryDialog::Relink(sw, String::new()));
                }
                KeyCode::Char('d') if sw.binary_status() == BinaryStatus::Missing => {
                    self.inventory_dialog = Some(InventoryDialog::Forget(sw));
                }
                _ => self.inventory_dialog = Some(InventoryDialog::Choose(sw)),
            },
            InventoryDialog::Relink(sw, mut input) => match code {
                KeyCode::Esc => self.inventory_dialog = Some(InventoryDialog::Choose(sw)),
                KeyCode::Enter => match self.db.relink_missing_software(sw.id, Path::new(&input)) {
                    Ok(()) => {
                        self.set_success("Relinked executable; history preserved.");
                        let _ = self.refresh();
                    }
                    Err(e) => {
                        self.set_error(format!("Relink failed: {}", e));
                        self.inventory_dialog = Some(InventoryDialog::Relink(sw, input));
                    }
                },
                KeyCode::Backspace => {
                    input.pop();
                    self.inventory_dialog = Some(InventoryDialog::Relink(sw, input));
                }
                KeyCode::Char(c) => {
                    input.push(c);
                    self.inventory_dialog = Some(InventoryDialog::Relink(sw, input));
                }
                _ => self.inventory_dialog = Some(InventoryDialog::Relink(sw, input)),
            },
            InventoryDialog::Forget(sw) => match code {
                KeyCode::Char('y') => match self.db.forget_missing_software(sw.id) {
                    Ok(()) => {
                        self.set_success("Missing inventory entry forgotten. No files removed.");
                        let _ = self.refresh();
                    }
                    Err(e) => self.set_error(format!("Cannot forget: {}", e)),
                },
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('q') => {
                    self.inventory_dialog = Some(InventoryDialog::Choose(sw));
                }
                _ => self.inventory_dialog = Some(InventoryDialog::Forget(sw)),
            },
        }
    }

    pub fn visible_software(&self) -> Vec<&SoftwareRecord> {
        let query = self.software_query.to_lowercase();
        self.software_list
            .iter()
            .filter(|sw| {
                (!self.missing_only || sw.binary_status() == BinaryStatus::Missing)
                    && (query.is_empty()
                        || sw.name.to_lowercase().contains(&query)
                        || sw
                            .primary_binary_path
                            .as_ref()
                            .is_some_and(|p| p.to_string_lossy().to_lowercase().contains(&query)))
            })
            .collect()
    }
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = fs::metadata(path) {
            return metadata.is_file() && (metadata.permissions().mode() & 0o111 != 0);
        }
    }
    false
}
