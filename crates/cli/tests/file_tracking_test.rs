use installmon_cli::daemon::run_daemon_with_stop;
use installmon_database::Database;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use uuid::Uuid;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{}-{}", prefix, Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn make_script(path: &PathBuf, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn daemon_tracks_created_and_edited_files_for_non_pkg_managers_and_excludes_apt() {
    let fixture = TempDir::new("installmon-filetrack");
    let watch_dir = fixture.0.join("watched");
    let bin_dir = fixture.0.join("bin");
    fs::create_dir_all(&watch_dir).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();

    let db_path = fixture.0.join("test.db");
    let existing_file = watch_dir.join("existing.conf");
    let created_file = watch_dir.join("new-tool");
    let apt_file = watch_dir.join("apt-managed.txt");
    fs::write(&existing_file, "initial\n").unwrap();

    let fake_curl = bin_dir.join("curl");
    make_script(
        &fake_curl,
        &format!(
            "#!/bin/sh\nsleep 0.7\nprintf 'downloaded' > '{}'\nprintf 'updated\\n' >> '{}'\nsleep 0.3\n",
            created_file.display(),
            existing_file.display()
        ),
    );

    let fake_apt = bin_dir.join("apt-get");
    make_script(
        &fake_apt,
        &format!(
            "#!/bin/sh\nsleep 0.7\nprintf 'from-apt' > '{}'\nsleep 0.3\n",
            apt_file.display()
        ),
    );

    let running = Arc::new(AtomicBool::new(true));
    let running_clone = Arc::clone(&running);
    let db_path_clone = db_path.clone();
    let watch_dir_clone = watch_dir.clone();

    let daemon_thread = thread::spawn(move || {
        let db = Database::open(&db_path_clone).unwrap();
        run_daemon_with_stop(false, &db, vec![watch_dir_clone], &running_clone, false).unwrap();
    });

    // Give the daemon time to attach inotify watches and take the initial /proc snapshot.
    thread::sleep(Duration::from_millis(250));

    // 1. Run excluded distribution package manager first (alone so there's no ambiguity).
    let apt_status = Command::new(&fake_apt)
        .arg("install")
        .arg("demo-pkg")
        .current_dir(&watch_dir)
        .status()
        .unwrap();
    assert!(apt_status.success());
    // Wait until the daemon sees the process exit and drains inotify events.
    thread::sleep(Duration::from_millis(800));

    // 2. Run fake curl download that creates `new-tool` and edits `existing.conf`.
    let curl_status = Command::new(&fake_curl)
        .arg("-o")
        .arg(&created_file)
        .arg("https://example.invalid/new-tool")
        .current_dir(&watch_dir)
        .status()
        .unwrap();
    assert!(curl_status.success());

    // Wait for the exit grace period (2s) so the daemon finalizes the session.
    thread::sleep(Duration::from_millis(3000));

    running.store(false, Ordering::SeqCst);
    daemon_thread.join().unwrap();

    let db = Database::open(&db_path).unwrap();
    let sessions = db.get_sessions(20).unwrap();

    let apt_session = sessions
        .iter()
        .find(|s| s.installer_identity.as_deref() == Some("apt-get"))
        .expect("expected apt-get session to be recorded");
    assert_eq!(apt_session.metadata["file_tracking_enabled"], false);
    assert_eq!(
        apt_session.metadata["file_tracking_skip_reason"],
        "package_manager_excluded"
    );
    assert!(
        db.get_artifacts_for_session(apt_session.id)
            .unwrap()
            .is_empty(),
        "excluded package manager must not record file artifacts"
    );
    assert!(
        db.get_evidence_for_session(apt_session.id)
            .unwrap()
            .is_empty(),
        "excluded package manager must not record file evidence"
    );

    let curl_session = sessions
        .iter()
        .find(|s| s.installer_identity.as_deref() == Some("curl"))
        .expect("expected curl session to be recorded");
    assert_eq!(curl_session.status, "completed");
    assert_eq!(curl_session.metadata["file_tracking_enabled"], true);
    assert_eq!(curl_session.metadata["exit_status_observed"], false);

    let artifacts = db.get_artifacts_for_session(curl_session.id).unwrap();
    let created_art = artifacts
        .iter()
        .find(|a| a.path == created_file)
        .expect("expected created file artifact");
    assert_eq!(created_art.file_type, "file:created");

    let modified_art = artifacts
        .iter()
        .find(|a| a.path == existing_file)
        .expect("expected modified file artifact");
    assert_eq!(modified_art.file_type, "file:modified");

    let evidence = db.get_evidence_for_session(curl_session.id).unwrap();
    assert!(evidence.iter().any(|e| e.category == "file_created"));
    assert!(evidence.iter().any(|e| e.category == "file_modified"));

    // Verify CLI `history --json` and `sessions` surface the tracked files and exclusion.
    let history_out = Command::new(env!("CARGO_BIN_EXE_installmon"))
        .args(["--database"])
        .arg(&db_path)
        .args(["--json", "history"])
        .output()
        .unwrap();
    assert!(history_out.status.success());
    let history_json: serde_json::Value = serde_json::from_slice(&history_out.stdout).unwrap();
    let history_arr = history_json.as_array().unwrap();
    let curl_hist = history_arr
        .iter()
        .find(|v| v["session_id"] == curl_session.id.to_string())
        .unwrap();
    assert_eq!(curl_hist["file_tracking_enabled"], true);
    assert!(curl_hist["files"].as_array().unwrap().len() >= 2);

    let apt_hist = history_arr
        .iter()
        .find(|v| v["session_id"] == apt_session.id.to_string())
        .unwrap();
    assert_eq!(apt_hist["file_tracking_enabled"], false);
    assert!(apt_hist["files"].as_array().unwrap().is_empty());

    let sessions_text = Command::new(env!("CARGO_BIN_EXE_installmon"))
        .args(["--database"])
        .arg(&db_path)
        .args(["sessions"])
        .output()
        .unwrap();
    assert!(sessions_text.status.success());
    let sessions_stdout = String::from_utf8_lossy(&sessions_text.stdout);
    assert!(sessions_stdout.contains("excluded"));
}
