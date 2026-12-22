use chrono::Utc;
use installmon_core::event::CollectionConfidence;
use installmon_core::provenance::{InstallationScope, WorkflowClassification};
use installmon_database::{
    ArtifactRecord, BinaryStatus, Database, InstallationRecord, SessionRecord, SoftwareRecord,
};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use uuid::Uuid;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("installmon-inventory-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn executable(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
    fn cli(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_installmon"))
            .arg("--database")
            .arg(self.0.join("inventory.db"))
            .arg("--json")
            .args(args)
            .output()
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn record(path: &Path) -> SoftwareRecord {
    SoftwareRecord {
        id: Uuid::new_v4(),
        name: "example-tool".into(),
        display_name: None,
        primary_binary_path: Some(path.into()),
        scope: InstallationScope::User,
        discovered_at: Utc::now(),
        last_seen_at: Utc::now(),
        metadata: serde_json::json!({"source": "fixture"}),
    }
}
fn json(output: Output) -> serde_json::Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn path_status_distinguishes_missing_broken_links_and_unverifiable_paths() {
    let f = Fixture::new();
    let executable = f.executable("present");
    assert_eq!(record(&executable).binary_status(), BinaryStatus::Present);
    let missing = f.0.join("absent");
    let broken = f.0.join("broken");
    symlink(&missing, &broken).unwrap();
    assert_eq!(record(&broken).binary_status(), BinaryStatus::Missing);
    assert_eq!(
        record(&executable.join("child")).binary_status(),
        BinaryStatus::Missing
    );
    let loop_path = f.0.join("loop");
    symlink(&loop_path, &loop_path).unwrap();
    assert_eq!(
        record(&loop_path).binary_status(),
        BinaryStatus::Inaccessible
    );
    let mut unknown = record(&missing);
    unknown.primary_binary_path = None;
    assert_eq!(unknown.binary_status(), BinaryStatus::Unknown);
    let db = Database::in_memory().unwrap();
    for sw in [record(&executable), record(&loop_path), unknown] {
        db.insert_software(&sw).unwrap();
        assert!(db.forget_missing_software(sw.id).is_err());
    }
    assert_eq!(db.count_software().unwrap(), 3);
}

#[test]
fn cli_forget_previews_and_requires_confirmation_without_removing_files() {
    let f = Fixture::new();
    let db = Database::open(f.0.join("inventory.db")).unwrap();
    let broken = f.0.join("broken");
    symlink(f.0.join("gone"), &broken).unwrap();
    let sw = record(&broken);
    db.insert_software(&sw).unwrap();
    let entries = json(f.cli(&["list", "--missing"]));
    assert_eq!(entries[0]["binary_status"], "missing");
    assert_eq!(json(f.cli(&["software", "missing"])), entries);
    let preview = json(f.cli(&["software", "forget", &sw.id.to_string()]));
    assert_eq!(preview["action"], "preview");
    assert_eq!(db.count_software().unwrap(), 1);
    assert_eq!(
        json(f.cli(&["software", "forget", &sw.id.to_string(), "--yes"]))["action"],
        "forgotten"
    );
    assert_eq!(db.count_software().unwrap(), 0);
    assert!(
        fs::symlink_metadata(broken).is_ok(),
        "forget must not remove files or links"
    );
}

#[test]
fn reappeared_files_cannot_be_forgotten_or_relinked() {
    let f = Fixture::new();
    let db = Database::in_memory().unwrap();
    let sw = record(&f.0.join("returns"));
    db.insert_software(&sw).unwrap();
    f.executable("returns");
    let other = f.executable("other");
    assert!(db.forget_missing_software(sw.id).is_err());
    assert!(db.relink_missing_software(sw.id, &other).is_err());
    assert_eq!(db.get_all_software().unwrap()[0], sw);
}

#[test]
fn linked_history_blocks_forgetting_and_survives_relinking() {
    let f = Fixture::new();
    let db = Database::in_memory().unwrap();
    let sw = record(&f.0.join("old"));
    db.insert_software(&sw).unwrap();
    let session = SessionRecord {
        id: Uuid::new_v4(),
        started_at: Utc::now(),
        completed_at: Some(Utc::now()),
        status: "completed".into(),
        scope: InstallationScope::User,
        root_pid: None,
        initiating_command: None,
        classification: WorkflowClassification::InferredWorkflow,
        confidence: CollectionConfidence::Medium,
        installer_identity: None,
        metadata: serde_json::json!({}),
    };
    db.insert_session(&session).unwrap();
    let installation = InstallationRecord {
        id: Uuid::new_v4(),
        software_id: sw.id,
        session_id: session.id,
        installed_at: Utc::now(),
        version: None,
        install_prefix: None,
        installer: None,
        classification: session.classification,
        confidence: session.confidence,
        scope: session.scope,
    };
    db.insert_installation(&installation).unwrap();
    let artifact = ArtifactRecord {
        id: Uuid::new_v4(),
        installation_id: Some(installation.id),
        session_id: session.id,
        path: f.0.join("old"),
        file_type: "file".into(),
        sha256: None,
        permissions: None,
        size_bytes: None,
        created_at: Utc::now(),
    };
    db.insert_artifact(&artifact).unwrap();
    assert!(db.forget_missing_software(sw.id).is_err());
    let new_path = f.executable("new");
    db.relink_missing_software(sw.id, &new_path).unwrap();
    let linked = db.get_all_software().unwrap().remove(0);
    assert_eq!(linked.id, sw.id);
    assert_eq!(linked.discovered_at, sw.discovered_at);
    assert_eq!(linked.primary_binary_path, Some(new_path));
    assert_eq!(linked.metadata["source"], "fixture");
    assert_eq!(
        linked.metadata["previous_binary_paths"][0]["path"],
        sw.primary_binary_path.unwrap().to_str().unwrap()
    );
    assert_eq!(
        db.get_installations_for_software(sw.id).unwrap(),
        vec![installation]
    );
    assert_eq!(
        db.get_artifacts_for_session(session.id).unwrap(),
        vec![artifact]
    );
}

#[test]
fn relink_rejects_nonexecutables_and_duplicate_paths() {
    let f = Fixture::new();
    let db = Database::in_memory().unwrap();
    let sw = record(&f.0.join("old"));
    db.insert_software(&sw).unwrap();
    assert!(db.relink_missing_software(sw.id, &f.0).is_err());
    let text = f.0.join("text");
    fs::write(&text, "no executable bit").unwrap();
    assert!(db.relink_missing_software(sw.id, &text).is_err());
    let existing = f.executable("existing");
    let mut other = record(&existing);
    other.name = "different".into();
    db.insert_software(&other).unwrap();
    assert!(db.relink_missing_software(sw.id, &existing).is_err());
    assert_eq!(db.get_software_by_name(&sw.name).unwrap().unwrap(), sw);
}

#[test]
fn cli_relink_updates_inspection_and_missing_filter() {
    let f = Fixture::new();
    let db = Database::open(f.0.join("inventory.db")).unwrap();
    let sw = record(&f.0.join("old"));
    db.insert_software(&sw).unwrap();
    let path = f.executable("new location");
    assert_eq!(
        json(f.cli(&[
            "software",
            "relink",
            &sw.id.to_string(),
            path.to_str().unwrap()
        ]))["action"],
        "relinked"
    );
    assert_eq!(
        json(f.cli(&["inspect", &sw.id.to_string()]))["binary_status"],
        "present"
    );
    assert_eq!(json(f.cli(&["list", "--missing"])), serde_json::json!([]));
    assert!(!f
        .cli(&["software", "forget", &sw.id.to_string(), "--yes"])
        .status
        .success());
    assert!(path.is_file());
}

#[test]
fn cli_requires_uuid_for_ambiguous_names() {
    let f = Fixture::new();
    let db = Database::open(f.0.join("inventory.db")).unwrap();
    db.insert_software(&record(&f.0.join("first"))).unwrap();
    db.insert_software(&record(&f.0.join("second"))).unwrap();
    let output = f.cli(&["software", "forget", "example-tool", "--yes"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("UUID"));
    assert_eq!(db.count_software().unwrap(), 2);
}
