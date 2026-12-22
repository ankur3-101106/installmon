use anyhow::{bail, Result};
use installmon_database::{BinaryStatus, Database, SoftwareRecord};
use serde_json::json;

use crate::SoftwareAction;

pub fn execute(db: &Database, is_json: bool, missing_only: bool) -> Result<()> {
    let software = db.get_all_software()?;
    let entries: Vec<_> = software
        .iter()
        .map(|sw| (sw, sw.binary_status()))
        .filter(|(_, status)| !missing_only || *status == BinaryStatus::Missing)
        .collect();
    if is_json {
        let entries: Vec<_> = entries
            .iter()
            .map(|(sw, status)| {
                let mut value = serde_json::to_value(sw)?;
                value["binary_status"] = serde_json::to_value(status)?;
                Ok(value)
            })
            .collect::<Result<_>>()?;
        println!("{}", serde_json::to_string_pretty(&entries)?);
    } else {
        println!("=== Tracked Software ===");
        println!(
            "{:<28} {:<8} {:<13} {:<36} PRIMARY BINARY",
            "NAME", "SCOPE", "STATUS", "SOFTWARE ID"
        );
        for (sw, status) in &entries {
            println!(
                "{:<28} {:<8} {:<13} {:<36} {}",
                sw.name,
                sw.scope.to_string(),
                status.to_string(),
                sw.id,
                sw.primary_binary_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "-".into())
            );
        }
        if entries.is_empty() {
            println!("No matching entries.");
        } else if entries
            .iter()
            .any(|(_, status)| *status == BinaryStatus::Missing)
        {
            println!("\nMissing entries: keep for history, use 'software relink <UUID> <PATH>', or preview 'software forget <UUID>'.");
        }
    }
    Ok(())
}

fn resolve(db: &Database, query: &str) -> Result<SoftwareRecord> {
    let matches: Vec<_> = db
        .get_all_software()?
        .into_iter()
        .filter(|sw| sw.name == query || sw.id.to_string() == query)
        .collect();
    match matches.len() {
        0 => bail!("Software '{}' not found", query),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => bail!("Multiple entries match '{}'; use the software UUID", query),
    }
}

pub fn manage(db: &Database, is_json: bool, action: SoftwareAction) -> Result<()> {
    match action {
        SoftwareAction::Missing => execute(db, is_json, true),
        SoftwareAction::Relink { software, path } => {
            let sw = resolve(db, &software)?;
            db.relink_missing_software(sw.id, &path)?;
            if is_json {
                println!("{}", json!({"action": "relinked", "id": sw.id}));
            } else {
                println!(
                    "Relinked {}. Identity and installation history preserved.",
                    sw.name
                );
            }
            Ok(())
        }
        SoftwareAction::Forget { software, yes } => {
            let sw = resolve(db, &software)?;
            if sw.binary_status() != BinaryStatus::Missing {
                bail!("Only confirmed missing paths can be forgotten");
            }
            if !db.get_installations_for_software(sw.id)?.is_empty() {
                bail!("Entry has linked installation history; keep it or relink its path");
            }
            if yes {
                db.forget_missing_software(sw.id)?;
            }
            if is_json {
                println!(
                    "{}",
                    json!({"action": if yes { "forgotten" } else { "preview" }, "id": sw.id, "name": sw.name, "path": sw.primary_binary_path, "confirmation_required": !yes})
                );
            } else if yes {
                println!("Forgot inventory entry {}. No files were removed.", sw.name);
            } else {
                println!("Would forget {} ({}) at {}. No changes made.\nRepeat with --yes to confirm; keep the entry by taking no action.", sw.name, sw.id,
                    sw.primary_binary_path.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
            }
            Ok(())
        }
    }
}
