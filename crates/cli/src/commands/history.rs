use anyhow::Result;
use installmon_database::Database;
use serde_json::json;

pub fn execute(db: &Database, is_json: bool, limit: usize) -> Result<()> {
    let sessions = db.get_sessions(limit)?;

    if is_json {
        let history: Vec<_> = sessions
            .iter()
            .map(|s| {
                let tracking_enabled = s
                    .metadata
                    .get("file_tracking_enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let files: Vec<_> = db
                    .get_artifacts_for_session(s.id)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|a| {
                        json!({
                            "path": a.path,
                            "file_type": a.file_type,
                            "size_bytes": a.size_bytes,
                            "permissions": a.permissions,
                        })
                    })
                    .collect();
                json!({
                    "session_id": s.id,
                    "timestamp": s.started_at,
                    "status": s.status,
                    "scope": s.scope.to_string(),
                    "classification": s.classification.to_string(),
                    "confidence": s.confidence.to_string(),
                    "command": s.initiating_command,
                    "file_tracking_enabled": tracking_enabled,
                    "files": files
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&history)?);
    } else {
        println!("=== Installation History Timeline (limit: {}) ===", limit);
        if sessions.is_empty() {
            println!("No installation history found.");
            return Ok(());
        }

        for (idx, s) in sessions.iter().enumerate() {
            let ts = s.started_at.format("%Y-%m-%d %H:%M:%S UTC");
            let cmd = s
                .initiating_command
                .as_deref()
                .unwrap_or("<unknown command>");
            let completed = s
                .completed_at
                .map(|c| format!(" (completed: {})", c.format("%H:%M:%S")))
                .unwrap_or_default();

            println!(
                "[{}] {} -> [{}] scope: {}{}",
                idx + 1,
                ts,
                s.status.to_uppercase(),
                s.scope,
                completed
            );
            println!("    Command       : {}", cmd);
            println!(
                "    Classification: {} [{}]",
                s.classification, s.confidence
            );
            println!("    Session ID    : {}", s.id);
            let tracking_enabled = s
                .metadata
                .get("file_tracking_enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            if !tracking_enabled {
                println!("    Files         : excluded (package manager)");
            } else {
                let artifacts = db.get_artifacts_for_session(s.id).unwrap_or_default();
                if artifacts.is_empty() {
                    println!("    Files         : none recorded");
                } else {
                    println!("    Files ({})     :", artifacts.len());
                    for art in artifacts {
                        println!("      - [{}] {}", art.file_type, art.path.display());
                    }
                }
            }
            println!();
        }
    }

    Ok(())
}
