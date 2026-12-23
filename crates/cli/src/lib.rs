use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

use installmon_database::Database;
use installmon_platform::database_path;

pub mod commands;
pub mod daemon;
pub mod logging;
pub mod tracker;

mod args;
pub use args::{Cli, Commands, ServiceAction, SoftwareAction};

pub fn run() -> Result<()> {
    let cli = Cli::parse();

    logging::init_logging(cli.verbose, cli.quiet, cli.json);

    let is_root = unsafe { libc::geteuid() == 0 };
    let is_system = cli.system || is_root;

    let db = match cli.database {
        Some(ref p) => Database::open(p)?,
        None => Database::open_default(is_system)?,
    };
    let db_path = db
        .path()
        .map(PathBuf::from)
        .unwrap_or_else(|| database_path(is_system));

    if cli.tui || matches!(cli.command, Some(Commands::Tui)) || cli.command.is_none() {
        return installmon_tui::run_tui_with_scope(db, is_system);
    }

    match cli.command.unwrap() {
        Commands::Tui => unreachable!(),
        Commands::Status => {
            commands::status::execute(&db, cli.json, &db_path)?;
        }
        Commands::Capabilities => {
            commands::capabilities::execute(&db, cli.json)?;
        }
        Commands::List { missing } => {
            commands::software::execute(&db, cli.json, missing)?;
        }
        Commands::Software { action } => {
            commands::software::manage(&db, cli.json, action)?;
        }
        Commands::Scan { directories } => {
            commands::scan::execute(&db, cli.json, directories)?;
        }
        Commands::Inspect { software } => {
            commands::inspect::execute(&db, cli.json, &software)?;
        }
        Commands::History { limit } => {
            commands::history::execute(&db, cli.json, limit)?;
        }
        Commands::Sessions { limit } => {
            commands::sessions::execute(&db, cli.json, limit)?;
        }
        Commands::Events {
            limit,
            offset,
            event_type,
            session,
        } => {
            commands::events::execute(&db, cli.json, limit, offset, event_type, session)?;
        }
        Commands::Audit => {
            commands::audit::execute(&db, cli.json)?;
        }
        Commands::Export {
            format,
            entity,
            out,
        } => {
            commands::export::execute(&db, &format, &entity, out)?;
        }
        Commands::Daemon => {
            daemon::run_daemon(is_system, &db)?;
        }
        Commands::Service { action } => match action.unwrap_or(ServiceAction::Status) {
            ServiceAction::Status => commands::service::execute_status(is_system, cli.json)?,
            ServiceAction::Setup | ServiceAction::Install => {
                commands::service::execute_setup(is_system)?
            }
            ServiceAction::Start => commands::service::execute_start(is_system)?,
            ServiceAction::Stop => commands::service::execute_stop(is_system)?,
            ServiceAction::Restart => commands::service::execute_restart(is_system)?,
            ServiceAction::Enable => commands::service::execute_enable(is_system)?,
            ServiceAction::Disable => commands::service::execute_disable(is_system)?,
            ServiceAction::Uninstall => commands::service::execute_uninstall(is_system)?,
        },
    }

    Ok(())
}
