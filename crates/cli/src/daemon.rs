use anyhow::Result;
use chrono::Utc;
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify, WatchDescriptor};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

use installmon_core::event::{CollectionConfidence, Event, MonitoringBackendType, ObservationKind};
use installmon_core::provenance::{InstallationScope, WorkflowClassification};
use installmon_core::sanitize::sanitize_arguments;
use installmon_database::{Database, SessionRecord, SoftwareRecord};
use installmon_platform::service::{
    remove_daemon_heartbeat, write_daemon_heartbeat, DaemonHeartbeat,
};
use installmon_platform::{data_dir, detect_platform_capabilities};

use crate::tracker::{
    build_ignored_paths, classify_inotify_mask, is_excluded_package_manager, is_watchable_dir,
    normalize_path, read_entry_metadata, read_proc_start_time, should_ignore_path,
    CorrelationOutcome, FileChangeKind, FileTracker, ProcessRegistration, MAX_DYNAMIC_WATCHES,
};

static RUNNING: AtomicBool = AtomicBool::new(true);

const WATCH_FLAGS: AddWatchFlags = AddWatchFlags::IN_CREATE
    .union(AddWatchFlags::IN_MOVED_TO)
    .union(AddWatchFlags::IN_MODIFY)
    .union(AddWatchFlags::IN_CLOSE_WRITE)
    .union(AddWatchFlags::IN_ATTRIB)
    .union(AddWatchFlags::IN_DELETE)
    .union(AddWatchFlags::IN_MOVED_FROM);

const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(500);
const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(100);
const SESSION_EXIT_GRACE_PERIOD: Duration = Duration::from_secs(2);

extern "C" fn handle_signal(_: libc::c_int) {
    RUNNING.store(false, Ordering::SeqCst);
}

/// Sets up standard Unix signal handling for graceful shutdown.
fn setup_signals() {
    RUNNING.store(true, Ordering::SeqCst);
    unsafe {
        libc::signal(libc::SIGINT, handle_signal as *const () as usize);
        libc::signal(libc::SIGTERM, handle_signal as *const () as usize);
    }
}

/// Continuous background daemon monitoring loop.
pub fn run_daemon(is_system: bool, db: &Database) -> Result<()> {
    setup_signals();
    let watched_dirs = default_watched_dirs(is_system);
    run_daemon_loop(is_system, db, watched_dirs, &RUNNING, true)
}

/// Runs the monitoring loop with explicit watch roots and stop flag.
/// Primarily useful for deterministic integration tests.
pub fn run_daemon_with_stop(
    is_system: bool,
    db: &Database,
    watched_dirs: Vec<PathBuf>,
    running: &AtomicBool,
    write_heartbeat: bool,
) -> Result<()> {
    run_daemon_loop(is_system, db, watched_dirs, running, write_heartbeat)
}

fn default_watched_dirs(is_system: bool) -> Vec<PathBuf> {
    let mut watched_dirs = Vec::new();
    if is_system {
        for d in &[
            "/usr/local/bin",
            "/usr/bin",
            "/opt",
            "/etc",
            "/usr/local/lib",
        ] {
            let p = PathBuf::from(d);
            if p.exists() && p.is_dir() {
                watched_dirs.push(p);
            }
        }
    } else {
        if let Ok(home) = std::env::var("HOME") {
            let home_p = PathBuf::from(home);
            for sub in &[".local/bin", ".cargo/bin", ".local/share", ".config"] {
                let p = home_p.join(sub);
                if p.exists() && p.is_dir() {
                    watched_dirs.push(p);
                }
            }
        }
        let usr_local = PathBuf::from("/usr/local/bin");
        if usr_local.exists() && usr_local.is_dir() && !watched_dirs.contains(&usr_local) {
            watched_dirs.push(usr_local);
        }
    }
    watched_dirs
}

fn add_dynamic_watch(
    inotify: &Inotify,
    watch_map: &mut HashMap<WatchDescriptor, PathBuf>,
    dir_to_wd: &mut HashMap<PathBuf, WatchDescriptor>,
    static_dirs: &HashSet<PathBuf>,
    tracker: &mut FileTracker,
    session_id: Uuid,
    dir: &Path,
) {
    let norm = normalize_path(dir);
    if !is_watchable_dir(&norm) || static_dirs.contains(&norm) {
        return;
    }
    if dir_to_wd.contains_key(&norm) {
        tracker.record_dynamic_watch(session_id, norm);
        return;
    }
    if tracker.dynamic_watch_count() >= MAX_DYNAMIC_WATCHES {
        return;
    }
    if let Ok(wd) = inotify.add_watch(&norm, WATCH_FLAGS) {
        tracing::debug!("Added dynamic session watch: {}", norm.display());
        watch_map.insert(wd, norm.clone());
        dir_to_wd.insert(norm.clone(), wd);
        tracker.record_dynamic_watch(session_id, norm);
    }
}

fn run_daemon_loop(
    is_system: bool,
    db: &Database,
    watched_dirs: Vec<PathBuf>,
    running: &AtomicBool,
    write_heartbeat: bool,
) -> Result<()> {
    tracing::info!(
        "Starting InstallMon continuous background daemon (scope: {})",
        if is_system { "system" } else { "user" }
    );

    let pid = std::process::id();
    let started_at = Utc::now();
    let _caps = detect_platform_capabilities();

    let static_dirs: HashSet<PathBuf> = watched_dirs.iter().map(|p| normalize_path(p)).collect();

    // Initialize Inotify instance
    let inotify_opt = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC).ok();
    let mut watch_map: HashMap<WatchDescriptor, PathBuf> = HashMap::new();
    let mut dir_to_wd: HashMap<PathBuf, WatchDescriptor> = HashMap::new();

    if let Some(ref inotify) = inotify_opt {
        for dir in &watched_dirs {
            let norm = normalize_path(dir);
            if let Ok(wd) = inotify.add_watch(&norm, WATCH_FLAGS) {
                watch_map.insert(wd, norm.clone());
                dir_to_wd.insert(norm.clone(), wd);
                tracing::debug!("Watching filesystem directory: {}", norm.display());
            }
        }
    }

    let mut active_backends = vec!["procfs".to_string()];
    if inotify_opt.is_some() {
        active_backends.push("inotify".to_string());
    }

    let monitored_paths_str: Vec<String> = watched_dirs
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();

    let mut events_recorded: u64 = 0;
    let mut sessions_recorded: u64 = 0;

    if write_heartbeat {
        let heartbeat = DaemonHeartbeat {
            pid,
            started_at,
            last_heartbeat: Utc::now(),
            is_system,
            events_recorded,
            sessions_recorded,
            active_backends: active_backends.clone(),
            monitored_paths: monitored_paths_str.clone(),
        };
        let _ = write_daemon_heartbeat(is_system, &heartbeat);
    }

    let ignored_paths = build_ignored_paths(db.path(), &data_dir(is_system));
    let mut tracker = FileTracker::new(ignored_paths);

    // Pre-populate with our own PID and existing PIDs (paired with start time) so we only
    // track newly started commands and properly notice PID reuse.
    let mut seen_pids: HashMap<u32, Option<u64>> = HashMap::new();
    seen_pids.insert(pid, read_proc_start_time(pid));
    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            if let Ok(p) = entry.file_name().to_string_lossy().parse::<u32>() {
                seen_pids.insert(p, read_proc_start_time(p));
            }
        }
    }

    let mut last_heartbeat_time = Instant::now();

    tracing::info!("InstallMon daemon initialized. Entering continuous observation loop.");

    while running.load(Ordering::SeqCst) {
        // 1. Process inspection via /proc first so new sessions and dynamic watches are
        //    registered before draining filesystem events.
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Ok(proc_pid) = name.to_string_lossy().parse::<u32>() else {
                    continue;
                };
                if proc_pid == pid {
                    continue;
                }
                let start_time = read_proc_start_time(proc_pid);
                if let Some(&prev_start) = seen_pids.get(&proc_pid) {
                    if prev_start == start_time {
                        continue;
                    }
                }

                let Some(proc) = inspect_process(proc_pid) else {
                    continue;
                };
                seen_pids.insert(proc_pid, start_time);

                match tracker.check_parent(
                    proc_pid,
                    proc.ppid,
                    &proc.comm,
                    &proc.cmdline,
                    proc.cwd.as_deref(),
                    start_time,
                ) {
                    ProcessRegistration::ExcludedDescendant => {
                        tracing::debug!(
                            "Skipping file tracking for package manager child [PID: {}]: {}",
                            proc_pid,
                            proc.comm
                        );
                        continue;
                    }
                    ProcessRegistration::AttachedToSession {
                        session_id,
                        new_watch_dirs,
                    } => {
                        if let Some(ref inotify) = inotify_opt {
                            for dir in &new_watch_dirs {
                                add_dynamic_watch(
                                    inotify,
                                    &mut watch_map,
                                    &mut dir_to_wd,
                                    &static_dirs,
                                    &mut tracker,
                                    session_id,
                                    dir,
                                );
                            }
                        }
                        continue;
                    }
                    ProcessRegistration::NewRoot => {}
                }

                if let Some((classification, category)) =
                    classify_installer_comm(&proc.comm, &proc.cmdline)
                {
                    let excluded = is_excluded_package_manager(category);
                    tracing::info!(
                        "Detected installer process [PID: {}]: {} ({:?}, file_tracking: {})",
                        proc_pid,
                        proc.comm,
                        classification,
                        !excluded
                    );

                    let sanitized_args = sanitize_arguments(&proc.cmdline);
                    let exe_path = PathBuf::from(
                        proc.cmdline
                            .first()
                            .cloned()
                            .unwrap_or_else(|| proc.comm.clone()),
                    );

                    let mut metadata = json!({
                        "ppid": proc.ppid,
                        "cwd": proc.cwd.as_ref().map(|p| p.to_string_lossy().to_string()),
                        "category": category,
                        "observed_by": "daemon_procfs",
                        "file_tracking_enabled": !excluded,
                    });
                    if excluded {
                        if let Some(obj) = metadata.as_object_mut() {
                            obj.insert(
                                "file_tracking_skip_reason".into(),
                                json!("package_manager_excluded"),
                            );
                        }
                    }

                    let session_id = Uuid::new_v4();
                    let session = SessionRecord {
                        id: session_id,
                        started_at: Utc::now(),
                        completed_at: None,
                        status: "active".to_string(),
                        scope: if proc.euid == 0 {
                            InstallationScope::System
                        } else {
                            InstallationScope::User
                        },
                        root_pid: Some(proc_pid),
                        initiating_command: Some(sanitized_args.join(" ")),
                        classification,
                        confidence: CollectionConfidence::High,
                        installer_identity: Some(proc.comm.clone()),
                        metadata,
                    };
                    if let Ok(()) = db.insert_session(&session) {
                        sessions_recorded += 1;
                    }

                    let event = Event {
                        id: Uuid::new_v4(),
                        timestamp: Utc::now(),
                        event_type: installmon_core::event::EventType::ProcessExec,
                        pid: proc_pid,
                        ppid: proc.ppid,
                        uid: proc.uid,
                        euid: proc.euid,
                        executable_path: exe_path,
                        arguments: sanitized_args,
                        working_directory: proc.cwd.clone(),
                        target_path: None,
                        destination_path: None,
                        backend: MonitoringBackendType::Procfs,
                        confidence: CollectionConfidence::High,
                        observation_kind: ObservationKind::Direct,
                        session_id: Some(session_id),
                        metadata: json!({
                            "comm": proc.comm,
                            "category": category,
                            "classification": classification.to_string(),
                            "file_tracking_enabled": !excluded,
                        }),
                    };
                    if let Ok(()) = db.insert_event(&event) {
                        events_recorded += 1;
                    }

                    if excluded {
                        tracker.register_excluded_package_manager(proc_pid, start_time);
                    } else {
                        let watch_candidates = tracker.register_tracked_session(
                            session,
                            category,
                            proc_pid,
                            start_time,
                            &proc.comm,
                            &proc.cmdline,
                            proc.cwd,
                        );
                        if let Some(ref inotify) = inotify_opt {
                            for dir in &watch_candidates {
                                add_dynamic_watch(
                                    inotify,
                                    &mut watch_map,
                                    &mut dir_to_wd,
                                    &static_dirs,
                                    &mut tracker,
                                    session_id,
                                    dir,
                                );
                            }
                        }
                    }
                }
            }
        }

        // 2. Filesystem events via inotify
        if let Some(ref inotify) = inotify_opt {
            if let Ok(events) = inotify.read_events() {
                let fd_targets = if tracker.has_active_sessions() {
                    tracker.collect_open_fd_targets()
                } else {
                    HashMap::new()
                };

                for ev in events {
                    if ev.mask.contains(AddWatchFlags::IN_Q_OVERFLOW) {
                        tracing::warn!("inotify event queue overflowed; some file changes may have been missed");
                        continue;
                    }
                    if ev.mask.contains(AddWatchFlags::IN_IGNORED) {
                        if let Some(removed_dir) = watch_map.remove(&ev.wd) {
                            dir_to_wd.remove(&removed_dir);
                        }
                        continue;
                    }

                    let Some(dir) = watch_map.get(&ev.wd).cloned() else {
                        continue;
                    };
                    let Some(name) = ev.name else {
                        continue;
                    };
                    let Some(change_kind) = classify_inotify_mask(ev.mask) else {
                        continue;
                    };

                    let filename = name.to_string_lossy();
                    let target_path = normalize_path(&dir.join(&*filename));
                    if should_ignore_path(&target_path, &tracker.ignored_paths) {
                        continue;
                    }

                    let is_static_root = static_dirs.contains(&dir);
                    let meta = if change_kind == FileChangeKind::Deleted {
                        Default::default()
                    } else {
                        read_entry_metadata(&target_path)
                    };

                    let is_exec = meta.is_executable;
                    match tracker.correlate_file_change(&target_path, is_static_root, &fd_targets) {
                        CorrelationOutcome::Matched {
                            session_id,
                            matched_pid,
                            attribution,
                            confidence,
                            observation_kind,
                        } => {
                            if tracker.record_session_file_change(
                                db,
                                session_id,
                                &target_path,
                                change_kind,
                                &meta,
                                matched_pid,
                                attribution,
                                confidence,
                                observation_kind,
                                pid,
                                Some(&dir),
                            ) {
                                events_recorded += 1;
                            }

                            // Dynamically watch newly created subdirectories within a tracked
                            // session so nested writes (e.g. tar/git/make) are captured.
                            if change_kind == FileChangeKind::Created && meta.entry_kind == "dir" {
                                add_dynamic_watch(
                                    inotify,
                                    &mut watch_map,
                                    &mut dir_to_wd,
                                    &static_dirs,
                                    &mut tracker,
                                    session_id,
                                    &target_path,
                                );
                            }
                        }
                        CorrelationOutcome::Ambiguous {
                            candidate_session_ids,
                        } => {
                            let event = Event {
                                id: Uuid::new_v4(),
                                timestamp: Utc::now(),
                                event_type: change_kind.event_type(),
                                pid: 0,
                                ppid: None,
                                uid: unsafe { libc::getuid() },
                                euid: unsafe { libc::geteuid() },
                                executable_path: target_path.clone(),
                                arguments: Vec::new(),
                                working_directory: Some(dir.clone()),
                                target_path: Some(target_path.clone()),
                                destination_path: None,
                                backend: MonitoringBackendType::Inotify,
                                confidence: CollectionConfidence::Low,
                                observation_kind: ObservationKind::Inferred,
                                session_id: None,
                                metadata: json!({
                                    "monitored_dir": dir.to_string_lossy(),
                                    "change_kind": change_kind.as_str(),
                                    "entry_kind": meta.entry_kind,
                                    "is_executable": is_exec,
                                    "actor_known": false,
                                    "observer_pid": pid,
                                    "attribution_method": "ambiguous_concurrent_sessions",
                                    "candidate_sessions": candidate_session_ids,
                                }),
                            };
                            if let Err(e) = db.insert_event(&event) {
                                tracing::error!("Failed to record inotify event: {}", e);
                            } else {
                                events_recorded += 1;
                            }
                        }
                        CorrelationOutcome::Unmatched {
                            excluded_pkg_mgr_active,
                        } => {
                            let mut metadata = json!({
                                "monitored_dir": dir.to_string_lossy(),
                                "change_kind": change_kind.as_str(),
                                "entry_kind": meta.entry_kind,
                                "is_executable": is_exec,
                                "actor_known": false,
                                "observer_pid": pid,
                            });
                            if excluded_pkg_mgr_active {
                                if let Some(obj) = metadata.as_object_mut() {
                                    obj.insert(
                                        "file_tracking_skip_reason".into(),
                                        json!("package_manager_excluded"),
                                    );
                                }
                            }
                            let event = Event {
                                id: Uuid::new_v4(),
                                timestamp: Utc::now(),
                                event_type: change_kind.event_type(),
                                pid: 0,
                                ppid: None,
                                uid: unsafe { libc::getuid() },
                                euid: unsafe { libc::geteuid() },
                                executable_path: target_path.clone(),
                                arguments: Vec::new(),
                                working_directory: Some(dir.clone()),
                                target_path: Some(target_path.clone()),
                                destination_path: None,
                                backend: MonitoringBackendType::Inotify,
                                confidence: CollectionConfidence::High,
                                observation_kind: ObservationKind::Direct,
                                session_id: None,
                                metadata,
                            };
                            if let Err(e) = db.insert_event(&event) {
                                tracing::error!("Failed to record inotify event: {}", e);
                            } else {
                                events_recorded += 1;
                            }
                        }
                    }

                    // Auto-register new executable software in bin directories
                    if change_kind == FileChangeKind::Created && is_exec && dir.ends_with("bin") {
                        let sw_name = filename.to_string();
                        if let Ok(None) = db.get_software_by_name(&sw_name) {
                            let sw = SoftwareRecord {
                                id: Uuid::new_v4(),
                                name: sw_name.clone(),
                                display_name: Some(sw_name),
                                primary_binary_path: Some(target_path),
                                scope: if is_system {
                                    InstallationScope::System
                                } else {
                                    InstallationScope::User
                                },
                                discovered_at: Utc::now(),
                                last_seen_at: Utc::now(),
                                metadata: json!({ "source": "daemon_inotify_watch" }),
                            };
                            let _ = db.insert_software(&sw);
                        }
                    }
                }
            }
        }

        // 3. Reconcile exited sessions, flush tracked file summaries, and release unused watches
        let (extra_events, releasable_dirs) =
            tracker.reconcile_processes(db, SESSION_EXIT_GRACE_PERIOD, pid);
        events_recorded += extra_events;
        tracker.flush_dirty_sessions(db);

        if let Some(ref inotify) = inotify_opt {
            for dir in releasable_dirs {
                if !static_dirs.contains(&dir) {
                    if let Some(wd) = dir_to_wd.remove(&dir) {
                        watch_map.remove(&wd);
                        let _ = inotify.rm_watch(wd);
                    }
                }
            }
        }

        // Keep seen_pids map bounded
        if seen_pids.len() > 10_000 {
            seen_pids.retain(|p, _| Path::new(&format!("/proc/{}", p)).exists());
        }

        // 4. Heartbeat update every 2 seconds
        if write_heartbeat && last_heartbeat_time.elapsed() >= Duration::from_secs(2) {
            let hb = DaemonHeartbeat {
                pid,
                started_at,
                last_heartbeat: Utc::now(),
                is_system,
                events_recorded,
                sessions_recorded,
                active_backends: active_backends.clone(),
                monitored_paths: monitored_paths_str.clone(),
            };
            let _ = write_daemon_heartbeat(is_system, &hb);
            last_heartbeat_time = Instant::now();
        }

        let sleep_dur = if tracker.has_active_sessions() {
            ACTIVE_POLL_INTERVAL
        } else {
            IDLE_POLL_INTERVAL
        };
        thread::sleep(sleep_dur);
    }

    tracing::info!("InstallMon daemon stopping gracefully.");
    tracker.finalize_all_on_shutdown(db);
    if write_heartbeat {
        remove_daemon_heartbeat(is_system);
    }
    Ok(())
}

struct ParsedProcess {
    comm: String,
    cmdline: Vec<String>,
    ppid: Option<u32>,
    cwd: Option<PathBuf>,
    uid: u32,
    euid: u32,
}

/// Reads process metadata from `/proc/[pid]`.
fn inspect_process(pid: u32) -> Option<ParsedProcess> {
    let proc_dir = PathBuf::from(format!("/proc/{}", pid));
    if !proc_dir.exists() {
        return None;
    }

    let comm = fs::read_to_string(proc_dir.join("comm"))
        .ok()?
        .trim()
        .to_string();

    let cmdline_bytes = fs::read(proc_dir.join("cmdline")).ok()?;
    let cmdline: Vec<String> = cmdline_bytes
        .split(|&b| b == 0)
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| String::from_utf8_lossy(chunk).to_string())
        .collect();

    let mut ppid = None;
    let mut uid = 1000;
    let mut euid = 1000;

    if let Ok(status) = fs::read_to_string(proc_dir.join("status")) {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("PPid:\t") {
                ppid = rest.trim().parse::<u32>().ok();
            } else if let Some(rest) = line.strip_prefix("Uid:\t") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if let Some(u) = parts.first().and_then(|s| s.parse::<u32>().ok()) {
                    uid = u;
                }
                if let Some(eu) = parts.get(1).and_then(|s| s.parse::<u32>().ok()) {
                    euid = eu;
                }
            }
        }
    }

    let cwd = fs::read_link(proc_dir.join("cwd")).ok();

    Some(ParsedProcess {
        comm,
        cmdline,
        ppid,
        cwd,
        uid,
        euid,
    })
}

/// Classifies whether a process is an installation workflow based on comm and cmdline.
pub fn classify_installer_comm(
    comm: &str,
    cmdline: &[String],
) -> Option<(WorkflowClassification, &'static str)> {
    let comm_lower = comm.to_lowercase();
    let full_cmd = cmdline.join(" ").to_lowercase();

    // 1. Direct Downloads
    if matches!(comm_lower.as_str(), "curl" | "wget" | "aria2c") {
        return Some((WorkflowClassification::KnownWorkflow, "direct_download"));
    }

    // 2. Package Managers (logged by the package manager itself; excluded from file tracking)
    if matches!(
        comm_lower.as_str(),
        "apt" | "apt-get" | "dpkg" | "pacman" | "dnf" | "yum" | "zypper" | "apk"
    ) {
        return Some((
            WorkflowClassification::KnownWorkflow,
            "distribution_package",
        ));
    }

    // 3. Language Package Managers
    if matches!(
        comm_lower.as_str(),
        "cargo" | "pip" | "pip3" | "uv" | "npm" | "pnpm" | "yarn" | "gem"
    ) || (comm_lower == "go" && full_cmd.contains("go install"))
    {
        return Some((WorkflowClassification::KnownWorkflow, "language_ecosystem"));
    }

    // 4. Build Systems
    if matches!(
        comm_lower.as_str(),
        "make" | "ninja" | "cmake" | "meson" | "gcc" | "g++" | "clang" | "rustc"
    ) {
        return Some((WorkflowClassification::KnownWorkflow, "source_build"));
    }

    // 5. Git Clones
    if comm_lower == "git" && (full_cmd.contains("clone") || full_cmd.contains("pull")) {
        return Some((WorkflowClassification::KnownWorkflow, "git_repository"));
    }

    // 6. Archive Extraction
    if matches!(
        comm_lower.as_str(),
        "tar" | "unzip" | "7z" | "xz" | "gzip" | "bzip2"
    ) {
        return Some((WorkflowClassification::KnownWorkflow, "archive_extraction"));
    }

    // 7. Scripts Executed for Installation
    if matches!(comm_lower.as_str(), "sh" | "bash" | "zsh")
        && (full_cmd.contains("install")
            || full_cmd.contains("setup")
            || full_cmd.contains("configure"))
    {
        return Some((WorkflowClassification::InferredWorkflow, "script_execution"));
    }

    // 8. Executable Installation / Deployment
    if matches!(comm_lower.as_str(), "install" | "cp")
        && (full_cmd.contains("/usr/local") || full_cmd.contains(".local/bin"))
    {
        return Some((
            WorkflowClassification::InferredWorkflow,
            "binary_deployment",
        ));
    }

    None
}
