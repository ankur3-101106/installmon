//! Command-line options and subcommands. Execution lives in lib.rs.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Parser, Debug)]
#[command(
    name = "installmon",
    version = "0.1.0",
    about = "InstallMon - Linux Software Installation Monitoring & Auditing",
    long_about = "Lightweight, Linux-native software installation monitoring and auditing system.\n\
                  Tracks how software enters, gets installed, and changes within a Linux environment."
)]
pub struct Cli {
    /// Emit machine-readable JSON output
    #[arg(long, global = true)]
    pub json: bool,

    /// Launch interactive Terminal User Interface (TUI)
    #[arg(long, global = true)]
    pub tui: bool,

    /// Explicit path to SQLite database file
    #[arg(short = 'd', long = "database", global = true)]
    pub database: Option<PathBuf>,

    /// Operate in system-wide mode (/var/lib/installmon) instead of user XDG mode
    #[arg(long, global = true)]
    pub system: bool,

    /// Increase logging verbosity (-v, -vv)
    #[arg(short = 'v', long = "verbose", action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,

    /// Silence log output
    #[arg(short = 'q', long = "quiet", global = true)]
    pub quiet: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Launch interactive Terminal User Interface (TUI)
    Tui,

    /// Show service status, database health, and active monitoring scope
    Status,

    /// Inspect kernel, distribution, and monitoring capability details
    Capabilities,

    /// List tracked software installations
    List {
        /// Show only entries whose recorded binary path is missing
        #[arg(long)]
        missing: bool,
    },

    /// Manage stale software inventory entries (keep, relink, or forget)
    Software {
        #[command(subcommand)]
        action: SoftwareAction,
    },

    /// Scan system PATH and directories to discover existing software binaries
    Scan {
        /// Optional explicit directories to scan instead of standard PATH
        #[arg(value_name = "DIRECTORIES")]
        directories: Vec<PathBuf>,
    },

    /// Inspect detailed provenance, evidence, and artifacts for a software package
    Inspect {
        /// Software name or UUID to inspect
        #[arg(value_name = "SOFTWARE")]
        software: String,
    },

    /// Show timeline of recorded installation sessions
    History {
        /// Maximum number of history entries to return
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
    },

    /// List installation sessions
    Sessions {
        /// Maximum number of sessions to display
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
    },

    /// Query raw observed lifecycle events
    Events {
        /// Maximum number of events to display
        #[arg(short, long, default_value_t = 50)]
        limit: usize,

        /// Offset index for pagination
        #[arg(long, default_value_t = 0)]
        offset: usize,

        /// Filter by specific event type (e.g. process_exec, file_create)
        #[arg(short = 't', long = "type")]
        event_type: Option<String>,

        /// Filter by installation session ID
        #[arg(short = 's', long = "session")]
        session: Option<Uuid>,
    },

    /// Perform database integrity check and audit tracked software for anomalies
    Audit,

    /// Export database records to JSON or JSON-Lines format
    Export {
        /// Export format: 'json' or 'jsonl'
        #[arg(short = 'f', long, default_value = "json")]
        format: String,

        /// Data entity to export: 'all', 'events', 'sessions', or 'software'
        #[arg(short = 'e', long, default_value = "all")]
        entity: String,

        /// Output file path (defaults to stdout)
        #[arg(short = 'o', long)]
        out: Option<PathBuf>,
    },

    /// Run the continuous background monitoring daemon (observes processes and filesystem)
    Daemon,

    /// Manage continuous background service (setup, start, stop, restart, status)
    Service {
        #[command(subcommand)]
        action: Option<ServiceAction>,
    },
}

#[derive(Subcommand, Debug)]
pub enum SoftwareAction {
    /// Show missing entries; keeping them requires no action
    Missing,
    /// Point a missing entry at an existing executable, preserving history
    Relink {
        /// Exact software name or UUID
        software: String,
        /// Replacement executable path
        path: PathBuf,
    },
    /// Forget a missing entry with no linked installations (never removes files)
    Forget {
        /// Exact software name or UUID
        software: String,
        /// Confirm removing this inventory record; otherwise preview only
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum ServiceAction {
    /// Show service state, PID, uptime, and live daemon heartbeat
    Status,
    /// Install systemd service unit and start background monitoring
    Setup,
    /// Install systemd service unit and start background monitoring (alias for setup)
    Install,
    /// Start the background service
    Start,
    /// Stop the background service
    Stop,
    /// Restart the background service
    Restart,
    /// Enable service auto-start on system boot or login
    Enable,
    /// Disable service auto-start on system boot or login
    Disable,
    /// Cleanly uninstall the service unit
    Uninstall,
}
