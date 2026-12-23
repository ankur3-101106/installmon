use anyhow::Result;
use installmon_database::Database;

pub fn execute(db: &Database, is_json: bool, limit: usize) -> Result<()> {
    let sessions = db.get_sessions(limit)?;

    if is_json {
        println!("{}", serde_json::to_string_pretty(&sessions)?);
    } else {
        println!("=== Tracked Installation Sessions (limit: {}) ===", limit);
        if sessions.is_empty() {
            println!("No installation sessions recorded yet.");
            return Ok(());
        }

        println!(
            "{:<36} {:<20} {:<10} {:<8} {:<18} {:<8} {:<9} INITIATING COMMAND",
            "SESSION ID", "STARTED AT", "STATUS", "SCOPE", "CLASSIFICATION", "CONF", "FILES"
        );
        println!("{}", "-".repeat(130));

        for s in &sessions {
            let ts = s.started_at.format("%Y-%m-%d %H:%M:%S").to_string();
            let cmd = s.initiating_command.as_deref().unwrap_or("-");
            let files_col = if s.metadata.get("file_tracking_enabled")
                == Some(&serde_json::Value::Bool(false))
            {
                "excluded".to_string()
            } else {
                db.get_artifacts_for_session(s.id)
                    .map(|items| items.len().to_string())
                    .unwrap_or_else(|_| "?".to_string())
            };

            println!(
                "{:<36} {:<20} {:<10} {:<8} {:<18} {:<8} {:<9} {}",
                s.id, ts, s.status, s.scope, s.classification, s.confidence, files_col, cmd
            );
        }
    }

    Ok(())
}
