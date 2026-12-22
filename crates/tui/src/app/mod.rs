//! Application state and data refresh. Input, inventory, and service actions live in sibling modules.

mod inventory;
mod navigation;
mod service;

use anyhow::Result;
use std::cell::Cell;
use std::time::Instant;

use installmon_core::capabilities::PlatformCapabilities;
use installmon_core::event::Event;
use installmon_database::{BinaryStatus, Database, SessionRecord, SoftwareRecord};
use installmon_platform::detect_platform_capabilities;
use installmon_platform::service::{get_service_status, ServiceStatusInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrentTab {
    Dashboard = 0,
    Software = 1,
    Sessions = 2,
    Events = 3,
    Audit = 4,
    Service = 5,
}

impl CurrentTab {
    pub fn next(self) -> Self {
        match self {
            Self::Dashboard => Self::Software,
            Self::Software => Self::Sessions,
            Self::Sessions => Self::Events,
            Self::Events => Self::Audit,
            Self::Audit => Self::Service,
            Self::Service => Self::Dashboard,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Dashboard => Self::Service,
            Self::Software => Self::Dashboard,
            Self::Sessions => Self::Software,
            Self::Events => Self::Sessions,
            Self::Audit => Self::Events,
            Self::Service => Self::Audit,
        }
    }

    pub fn titles() -> [&'static str; 6] {
        [
            "1 Overview",
            "2 Software",
            "3 Sessions",
            "4 Events",
            "5 Health",
            "6 Service",
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceCommand {
    Setup,
    Toggle,
    Restart,
    Autostart,
    Standalone,
    Uninstall,
}

impl ServiceCommand {
    pub const ALL: [Self; 6] = [
        Self::Setup,
        Self::Toggle,
        Self::Restart,
        Self::Autostart,
        Self::Standalone,
        Self::Uninstall,
    ];

    pub fn label(self, running: bool, enabled: bool) -> &'static str {
        match self {
            Self::Setup => "Set up and start monitoring",
            Self::Toggle if running => "Stop monitoring",
            Self::Toggle => "Start monitoring",
            Self::Restart => "Restart monitoring",
            Self::Autostart if enabled => "Disable automatic startup",
            Self::Autostart => "Enable automatic startup",
            Self::Standalone => "Advanced: start a standalone daemon",
            Self::Uninstall => "Remove service setup",
        }
    }
}

pub enum ServiceDialog {
    Choose(usize),
    Confirm(ServiceCommand),
}

pub enum InventoryDialog {
    Choose(SoftwareRecord),
    Relink(SoftwareRecord, String),
    Forget(SoftwareRecord),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Success,
    Warning,
    Error,
}

pub struct App {
    pub db: Database,
    pub is_system: bool,
    pub current_tab: CurrentTab,
    pub showing_help: bool,
    pub inventory_dialog: Option<InventoryDialog>,
    pub service_dialog: Option<ServiceDialog>,
    pub details_open: bool,
    pub detail_scroll: u16,
    /// Last rendered viewport bound; prevents paging past the end of details.
    pub detail_scroll_limit: Cell<u16>,
    pub missing_only: bool,
    pub software_query: String,
    pub search_backup: Option<String>,
    pub total_events: usize,
    pub total_sessions: usize,

    // Data
    pub capabilities: PlatformCapabilities,
    pub service_status: ServiceStatusInfo,
    pub software_list: Vec<SoftwareRecord>,
    pub sessions_list: Vec<SessionRecord>,
    pub events_list: Vec<Event>,
    pub audit_warnings: Vec<String>,
    pub integrity_status: String,

    // Selections
    pub selected_software: usize,
    pub selected_session: usize,
    pub selected_event: usize,
    pub selected_service: usize,

    // Notification toast
    pub status_message: Option<(String, Instant)>,
    pub status_kind: NoticeKind,
}

impl App {
    pub fn new(db: Database) -> Self {
        let caps = detect_platform_capabilities();
        let is_system = caps.is_root;
        Self::with_caps(db, is_system, caps)
    }

    pub fn with_scope(db: Database, is_system: bool) -> Self {
        let caps = detect_platform_capabilities();
        Self::with_caps(db, is_system, caps)
    }

    fn with_caps(db: Database, is_system: bool, caps: PlatformCapabilities) -> Self {
        let service_status = get_service_status(is_system);
        Self {
            db,
            is_system,
            current_tab: CurrentTab::Dashboard,
            showing_help: false,
            inventory_dialog: None,
            service_dialog: None,
            details_open: false,
            detail_scroll: 0,
            detail_scroll_limit: Cell::new(0),
            missing_only: false,
            software_query: String::new(),
            search_backup: None,
            total_events: 0,
            total_sessions: 0,
            capabilities: caps,
            service_status,
            software_list: Vec::new(),
            sessions_list: Vec::new(),
            events_list: Vec::new(),
            audit_warnings: Vec::new(),
            integrity_status: "Pending".to_string(),
            selected_software: 0,
            selected_session: 0,
            selected_event: 0,
            selected_service: 0,
            status_kind: NoticeKind::Info,
            status_message: Some((
                "Ready. Choose a view with Tab or 1–6. Press ? for help.".to_string(),
                Instant::now(),
            )),
        }
    }

    pub fn refresh(&mut self) -> Result<()> {
        self.capabilities = detect_platform_capabilities();
        self.service_status = get_service_status(self.is_system);
        self.software_list = self.db.get_all_software()?;
        self.selected_software = self
            .selected_software
            .min(self.visible_software().len().saturating_sub(1));
        self.sessions_list = self.db.get_sessions(100)?;
        self.events_list = self.db.get_events(100, 0, None, None)?;
        self.total_sessions = self.db.count_sessions()?;
        self.total_events = self.db.count_events()?;
        self.selected_session = self
            .selected_session
            .min(self.sessions_list.len().saturating_sub(1));
        self.selected_event = self
            .selected_event
            .min(self.events_list.len().saturating_sub(1));

        // Audit
        let mut warnings = Vec::new();
        self.integrity_status = match self.db.verify_integrity() {
            Ok(_) => "Passed (PRAGMA integrity_check ok)".to_string(),
            Err(e) => {
                let msg = format!("Integrity error: {}", e);
                warnings.push(msg.clone());
                msg
            }
        };

        for sw in &self.software_list {
            let status = sw.binary_status();
            if status != BinaryStatus::Present {
                warnings.push(format!(
                    "Binary {}: {} ({})",
                    status,
                    sw.name,
                    sw.primary_binary_path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "no path".into())
                ));
            }
        }

        for s in &self.sessions_list {
            if s.classification.to_string() == "unknown_workflow" {
                warnings.push(format!(
                    "Session {} has unknown workflow classification",
                    s.id
                ));
            }
        }

        self.audit_warnings = warnings;

        // Bound selections
        if !self.software_list.is_empty() && self.selected_software >= self.software_list.len() {
            self.selected_software = self.software_list.len() - 1;
        }
        if !self.sessions_list.is_empty() && self.selected_session >= self.sessions_list.len() {
            self.selected_session = self.sessions_list.len() - 1;
        }
        if !self.events_list.is_empty() && self.selected_event >= self.events_list.len() {
            self.selected_event = self.events_list.len() - 1;
        }

        Ok(())
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_kind = NoticeKind::Info;
        self.status_message = Some((msg.into(), Instant::now()));
    }

    pub fn has_modal(&self) -> bool {
        self.showing_help
            || self.inventory_dialog.is_some()
            || self.service_dialog.is_some()
            || self.search_backup.is_some()
    }
    pub fn set_success(&mut self, msg: impl Into<String>) {
        self.set_status(msg);
        self.status_kind = NoticeKind::Success;
    }
    pub fn set_error(&mut self, msg: impl Into<String>) {
        self.set_status(msg);
        self.status_kind = NoticeKind::Error;
    }
    pub fn set_warning(&mut self, msg: impl Into<String>) {
        self.set_status(msg);
        self.status_kind = NoticeKind::Warning;
    }
}
