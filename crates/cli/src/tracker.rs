//! Tracks files created or edited during non-package-manager installation sessions.
//!
//! Distribution package managers (`apt`, `apt-get`, `dpkg`, `pacman`, `dnf`, `yum`,
//! `zypper`, `apk`) already maintain their own logs, so they and their descendant
//! processes are excluded from file-change tracking.

use chrono::{DateTime, Utc};
use nix::sys::inotify::AddWatchFlags;
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use uuid::Uuid;

use installmon_core::event::{
    CollectionConfidence, Event, EventType, MonitoringBackendType, ObservationKind,
};
use installmon_core::sanitize::sanitize_string;
use installmon_database::{ArtifactRecord, Database, EvidenceRecord, SessionRecord};

/// Maximum number of file paths stored inline inside `session.metadata`.
const MAX_METADATA_FILES_PER_KIND: usize = 100;

/// Maximum number of temporary dynamic inotify watches managed for active sessions.
pub const MAX_DYNAMIC_WATCHES: usize = 64;

/// Category string assigned to distro package managers in `daemon::classify_installer_comm`.
pub const DISTRO_PACKAGE_CATEGORY: &str = "distribution_package";

/// Returns `true` when the installer category is a distribution package manager
/// whose file changes are already logged by the package manager itself.
pub fn is_excluded_package_manager(category: &str) -> bool {
    category == DISTRO_PACKAGE_CATEGORY
}

/// Decoded filesystem change kind derived from an inotify event mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileChangeKind {
    Created,
    Modified,
    AttributesChanged,
    Deleted,
}

impl FileChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Modified => "modified",
            Self::AttributesChanged => "attributes_changed",
            Self::Deleted => "deleted",
        }
    }

    pub fn event_type(self) -> EventType {
        match self {
            Self::Created => EventType::FileCreate,
            Self::Modified => EventType::FileModify,
            Self::AttributesChanged => EventType::PermissionChange,
            Self::Deleted => EventType::FileDelete,
        }
    }

    /// Returns whether this change should be stored in session file-tracking records
    /// (created or edited files).
    pub fn is_tracked_edit_or_create(self) -> bool {
        matches!(
            self,
            Self::Created | Self::Modified | Self::AttributesChanged
        )
    }

    /// Artifact `file_type` value combining entry kind (`file`, `dir`, `symlink`)
    /// with the observed change kind so existing CLI/TUI views remain informative.
    pub fn artifact_file_type(self, entry_kind: &str) -> String {
        format!("{}:{}", entry_kind, self.as_str())
    }

    pub fn evidence_category(self) -> &'static str {
        match self {
            Self::Created => "file_created",
            Self::Modified => "file_modified",
            Self::AttributesChanged => "file_attributes_changed",
            Self::Deleted => "file_deleted",
        }
    }

    /// Priority used when merging repeated events for the same file within one session.
    /// `Created` stays sticky so later writes to a newly created file remain `Created`.
    fn priority(self) -> u8 {
        match self {
            Self::Created => 3,
            Self::Modified => 2,
            Self::AttributesChanged => 1,
            Self::Deleted => 0,
        }
    }
}

/// Decodes an inotify event mask into a `FileChangeKind`.
pub fn classify_inotify_mask(mask: AddWatchFlags) -> Option<FileChangeKind> {
    if mask.contains(AddWatchFlags::IN_CREATE) || mask.contains(AddWatchFlags::IN_MOVED_TO) {
        Some(FileChangeKind::Created)
    } else if mask.contains(AddWatchFlags::IN_MODIFY)
        || mask.contains(AddWatchFlags::IN_CLOSE_WRITE)
    {
        Some(FileChangeKind::Modified)
    } else if mask.contains(AddWatchFlags::IN_ATTRIB) {
        Some(FileChangeKind::AttributesChanged)
    } else if mask.contains(AddWatchFlags::IN_DELETE) || mask.contains(AddWatchFlags::IN_MOVED_FROM)
    {
        Some(FileChangeKind::Deleted)
    } else {
        None
    }
}

/// Snapshot of filesystem metadata for a changed path.
#[derive(Debug, Clone)]
pub struct EntryMetadata {
    pub entry_kind: &'static str,
    pub size_bytes: Option<u64>,
    pub permissions: Option<u32>,
    pub is_executable: bool,
    pub modified_at: Option<SystemTime>,
    pub created_at: Option<SystemTime>,
}

impl Default for EntryMetadata {
    fn default() -> Self {
        Self {
            entry_kind: "file",
            size_bytes: None,
            permissions: None,
            is_executable: false,
            modified_at: None,
            created_at: None,
        }
    }
}

/// Reads metadata without following symlinks so symlinks and broken links are preserved accurately.
pub fn read_entry_metadata(path: &Path) -> EntryMetadata {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return EntryMetadata::default();
    };
    let ft = meta.file_type();
    let entry_kind = if ft.is_symlink() {
        "symlink"
    } else if ft.is_dir() {
        "dir"
    } else {
        "file"
    };
    let mode = meta.permissions().mode();
    EntryMetadata {
        entry_kind,
        size_bytes: if ft.is_file() { Some(meta.len()) } else { None },
        permissions: Some(mode & 0o7777),
        is_executable: ft.is_file() && (mode & 0o111 != 0),
        modified_at: meta.modified().ok(),
        created_at: meta.created().ok(),
    }
}

/// Parsed file and directory hints extracted from an installer command line.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CommandPathHints {
    pub explicit_files: HashSet<PathBuf>,
    pub target_dirs: HashSet<PathBuf>,
}

/// Extracts output file and directory targets from common non-package-manager commands.
pub fn extract_output_hints(
    comm: &str,
    cmdline: &[String],
    cwd: Option<&Path>,
) -> CommandPathHints {
    let mut hints = CommandPathHints::default();
    let comm_lower = comm.to_lowercase();
    let args = if cmdline.len() > 1 {
        &cmdline[1..]
    } else {
        &[]
    };

    let mut curl_remote_name = false;
    let mut curl_output_dir: Option<PathBuf> = None;
    let mut wget_dir_prefix: Option<PathBuf> = None;
    let mut aria_dir: Option<PathBuf> = None;
    let mut aria_out: Option<String> = None;
    let mut urls: Vec<&str> = Vec::new();
    let mut positionals: Vec<&str> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next = args.get(i + 1).map(|s| s.as_str());

        if arg.starts_with("http://") || arg.starts_with("https://") || arg.starts_with("ftp://") {
            urls.push(arg);
        }

        match comm_lower.as_str() {
            "curl" => {
                if matches!(arg, "-o" | "--output") {
                    if let Some(val) = next {
                        add_file_hint(&mut hints, val, cwd);
                        i += 1;
                    }
                } else if let Some(val) = arg.strip_prefix("--output=") {
                    add_file_hint(&mut hints, val, cwd);
                } else if arg.starts_with("-o") && arg.len() > 2 {
                    add_file_hint(&mut hints, &arg[2..], cwd);
                } else if arg == "--output-dir" {
                    if let Some(val) = next {
                        let resolved = resolve_path(val, cwd);
                        if let Some(p) = resolved {
                            hints.target_dirs.insert(p.clone());
                            curl_output_dir = Some(p);
                        }
                        i += 1;
                    }
                } else if let Some(val) = arg.strip_prefix("--output-dir=") {
                    if let Some(p) = resolve_path(val, cwd) {
                        hints.target_dirs.insert(p.clone());
                        curl_output_dir = Some(p);
                    }
                } else if matches!(arg, "-O" | "--remote-name" | "--remote-name-all")
                    || (arg.starts_with('-') && !arg.starts_with("--") && arg.contains('O'))
                {
                    curl_remote_name = true;
                }
            }
            "wget" => {
                if matches!(arg, "-O" | "--output-document") {
                    if let Some(val) = next {
                        add_file_hint(&mut hints, val, cwd);
                        i += 1;
                    }
                } else if let Some(val) = arg.strip_prefix("--output-document=") {
                    add_file_hint(&mut hints, val, cwd);
                } else if arg.starts_with("-O") && arg.len() > 2 {
                    add_file_hint(&mut hints, &arg[2..], cwd);
                } else if matches!(arg, "-P" | "--directory-prefix") {
                    if let Some(val) = next {
                        if let Some(p) = resolve_path(val, cwd) {
                            hints.target_dirs.insert(p.clone());
                            wget_dir_prefix = Some(p);
                        }
                        i += 1;
                    }
                } else if let Some(val) = arg.strip_prefix("--directory-prefix=") {
                    if let Some(p) = resolve_path(val, cwd) {
                        hints.target_dirs.insert(p.clone());
                        wget_dir_prefix = Some(p);
                    }
                }
            }
            "aria2c" => {
                if matches!(arg, "-d" | "--dir") {
                    if let Some(val) = next {
                        if let Some(p) = resolve_path(val, cwd) {
                            hints.target_dirs.insert(p.clone());
                            aria_dir = Some(p);
                        }
                        i += 1;
                    }
                } else if let Some(val) = arg.strip_prefix("--dir=") {
                    if let Some(p) = resolve_path(val, cwd) {
                        hints.target_dirs.insert(p.clone());
                        aria_dir = Some(p);
                    }
                } else if matches!(arg, "-o" | "--out") {
                    if let Some(val) = next {
                        aria_out = Some(val.to_string());
                        i += 1;
                    }
                } else if let Some(val) = arg.strip_prefix("--out=") {
                    aria_out = Some(val.to_string());
                }
            }
            "tar" => {
                if matches!(arg, "-C" | "--directory") {
                    if let Some(val) = next {
                        add_dir_hint(&mut hints, val, cwd);
                        i += 1;
                    }
                } else if let Some(val) = arg.strip_prefix("--directory=") {
                    add_dir_hint(&mut hints, val, cwd);
                }
            }
            "unzip" => {
                if arg == "-d" {
                    if let Some(val) = next {
                        add_dir_hint(&mut hints, val, cwd);
                        i += 1;
                    }
                } else if arg.starts_with("-d") && arg.len() > 2 {
                    add_dir_hint(&mut hints, &arg[2..], cwd);
                }
            }
            "install" | "cp" => {
                if matches!(arg, "-t" | "--target-directory") {
                    if let Some(val) = next {
                        add_dir_hint(&mut hints, val, cwd);
                        i += 1;
                    }
                } else if let Some(val) = arg.strip_prefix("--target-directory=") {
                    add_dir_hint(&mut hints, val, cwd);
                } else if matches!(
                    arg,
                    "-m" | "--mode" | "-o" | "--owner" | "-g" | "--group" | "-S" | "--suffix"
                ) {
                    // Skip the flag's value so it is not treated as a destination path.
                    i += 1;
                } else if arg == "--" {
                    positionals.extend(args[i + 1..].iter().map(|s| s.as_str()));
                    break;
                } else if !arg.starts_with('-') {
                    positionals.push(arg);
                }
            }
            "git" => {
                if arg == "--" {
                    positionals.extend(args[i + 1..].iter().map(|s| s.as_str()));
                    break;
                } else if !arg.starts_with('-') {
                    positionals.push(arg);
                }
            }
            "make" | "cmake" => {
                if let Some(val) = arg
                    .strip_prefix("PREFIX=")
                    .or_else(|| arg.strip_prefix("DESTDIR="))
                    .or_else(|| arg.strip_prefix("--prefix="))
                {
                    add_dir_hint(&mut hints, val, cwd);
                } else if arg == "--prefix" {
                    if let Some(val) = next {
                        add_dir_hint(&mut hints, val, cwd);
                        i += 1;
                    }
                }
            }
            _ => {}
        }

        i += 1;
    }

    if comm_lower == "curl" && curl_remote_name {
        let base_dir = curl_output_dir.as_deref().or(cwd);
        if let Some(dir) = base_dir {
            hints.target_dirs.insert(normalize_path(dir));
            for url in &urls {
                if let Some(name) = basename_from_url(url) {
                    hints.explicit_files.insert(normalize_path(&dir.join(name)));
                }
            }
        }
    }

    if comm_lower == "wget" {
        if let Some(dir) = wget_dir_prefix.as_deref().or(cwd) {
            if !urls.is_empty() && hints.explicit_files.is_empty() {
                hints.target_dirs.insert(normalize_path(dir));
                for url in urls {
                    if let Some(name) = basename_from_url(url) {
                        hints.explicit_files.insert(normalize_path(&dir.join(name)));
                    }
                }
            }
        }
    }

    if comm_lower == "aria2c" {
        let base_dir = aria_dir.as_deref().or(cwd);
        if let Some(out) = aria_out {
            add_file_hint(&mut hints, &out, base_dir);
        } else if let Some(dir) = base_dir {
            hints.target_dirs.insert(normalize_path(dir));
        }
    }

    if matches!(comm_lower.as_str(), "install" | "cp") && positionals.len() >= 2 {
        if let Some(dest) = positionals.last() {
            if let Some(resolved) = resolve_path(dest, cwd) {
                if resolved.is_dir() || dest.ends_with('/') {
                    hints.target_dirs.insert(resolved);
                } else {
                    if let Some(parent) = resolved.parent() {
                        hints.target_dirs.insert(parent.to_path_buf());
                    }
                    hints.explicit_files.insert(resolved);
                }
            }
        }
    }

    if comm_lower == "git" {
        if let Some(clone_idx) = positionals.iter().position(|&p| p == "clone") {
            let repo = positionals.get(clone_idx + 1).copied();
            let dest = positionals.get(clone_idx + 2).copied();
            if let Some(d) = dest {
                add_dir_hint(&mut hints, d, cwd);
            } else if let (Some(url), Some(base)) = (repo, cwd) {
                if let Some(name) = basename_from_url(url) {
                    let dir_name = name.strip_suffix(".git").unwrap_or(&name);
                    if !dir_name.is_empty() {
                        hints
                            .target_dirs
                            .insert(normalize_path(&base.join(dir_name)));
                    }
                }
            }
        }
    }

    hints
}

fn add_file_hint(hints: &mut CommandPathHints, raw: &str, cwd: Option<&Path>) {
    if let Some(resolved) = resolve_path(raw, cwd) {
        if let Some(parent) = resolved.parent() {
            if !parent.as_os_str().is_empty() {
                hints.target_dirs.insert(parent.to_path_buf());
            }
        }
        hints.explicit_files.insert(resolved);
    }
}

fn add_dir_hint(hints: &mut CommandPathHints, raw: &str, cwd: Option<&Path>) {
    if let Some(resolved) = resolve_path(raw, cwd) {
        hints.target_dirs.insert(resolved);
    }
}

fn resolve_path(raw: &str, cwd: Option<&Path>) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "-" || trimmed == "/dev/null" {
        return None;
    }
    let path = Path::new(trimmed);
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd?.join(path)
    };
    Some(normalize_path(&joined))
}

/// Lexically normalizes `.` and `..` components without requiring the path to exist.
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn basename_from_url(url: &str) -> Option<String> {
    let without_query = url.split(['?', '#']).next()?;
    let last = without_query.rsplit('/').next()?;
    if last.is_empty() || last == "." || last == ".." {
        None
    } else {
        Some(last.to_string())
    }
}

/// Returns `true` if `path` is an existing non-virtual directory safe to watch with inotify.
pub fn is_watchable_dir(path: &Path) -> bool {
    if !path.is_absolute() || !path.is_dir() {
        return false;
    }
    if path == Path::new("/") {
        return false;
    }
    for blocked in ["/proc", "/sys", "/dev", "/run"] {
        if path.starts_with(blocked) {
            return false;
        }
    }
    true
}

/// Builds the set of InstallMon's own state files (database, sidecars, heartbeat, logs)
/// so the daemon does not track its own writes as software changes.
pub fn build_ignored_paths(db_path: Option<&Path>, data_dir: &Path) -> HashSet<PathBuf> {
    let mut ignored = HashSet::new();
    if let Some(db) = db_path {
        let base = db.to_path_buf();
        ignored.insert(normalize_path(&base));
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut s = base.as_os_str().to_os_string();
            s.push(suffix);
            ignored.insert(normalize_path(Path::new(&s)));
        }
    }
    ignored.insert(normalize_path(&data_dir.join("daemon.json")));
    ignored.insert(normalize_path(&data_dir.join("daemon.log")));
    ignored
}

/// Returns `true` when `path` belongs to InstallMon's own persistence or logging files.
pub fn should_ignore_path(path: &Path, ignored_paths: &HashSet<PathBuf>) -> bool {
    let norm = normalize_path(path);
    if ignored_paths.contains(&norm) {
        return true;
    }
    if let Some(name) = norm.file_name().and_then(|n| n.to_str()) {
        if matches!(
            name,
            "installmon.db"
                | "installmon.db-wal"
                | "installmon.db-shm"
                | "installmon.db-journal"
                | "daemon.json"
                | "daemon.log"
        ) {
            return true;
        }
    }
    false
}

/// Reads `/proc/<pid>/stat` start time (field 22) to guard against PID reuse.
pub fn read_proc_start_time(pid: u32) -> Option<u64> {
    let content = fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    let end_comm = content.rfind(')')?;
    let after_comm = content.get(end_comm + 2..)?;
    // Field 3 (state) is index 0 after ") ", so field 22 (starttime) is index 19.
    after_comm.split_whitespace().nth(19)?.parse::<u64>().ok()
}

/// Best-effort reads open regular file paths from `/proc/<pid>/fd`.
pub fn read_open_fd_targets(pid: u32) -> HashSet<PathBuf> {
    let mut targets = HashSet::new();
    let Ok(entries) = fs::read_dir(format!("/proc/{}/fd", pid)) else {
        return targets;
    };
    for entry in entries.flatten() {
        if let Ok(target) = fs::read_link(entry.path()) {
            let s = target.to_string_lossy();
            if target.is_absolute()
                && !s.starts_with("/proc/")
                && !s.starts_with("/sys/")
                && !s.starts_with("/dev/")
            {
                let cleaned = s.strip_suffix(" (deleted)").unwrap_or(&s);
                targets.insert(normalize_path(Path::new(cleaned)));
            }
        }
    }
    targets
}

fn is_pid_alive(pid: u32, expected_start_time: Option<u64>) -> bool {
    let proc_dir = PathBuf::from(format!("/proc/{}", pid));
    if !proc_dir.exists() {
        return false;
    }
    match expected_start_time {
        Some(expected) => read_proc_start_time(pid) == Some(expected),
        None => true,
    }
}

/// Information about a single file changed during a tracked session.
#[derive(Debug, Clone)]
pub struct TrackedFile {
    pub path: PathBuf,
    pub kind: FileChangeKind,
    pub entry_kind: &'static str,
    pub size_bytes: Option<u64>,
    pub permissions: Option<u32>,
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub attribution: &'static str,
    pub confidence: CollectionConfidence,
    pub observation_kind: ObservationKind,
    pub evidence_kind: Option<FileChangeKind>,
}

/// An in-flight non-package-manager installation session with file tracking state.
#[derive(Debug)]
pub struct TrackedSession {
    pub record: SessionRecord,
    pub category: &'static str,
    pub root_pid: u32,
    pub root_start_time: Option<u64>,
    pub tracked_pids: HashMap<u32, Option<u64>>,
    pub cwd: Option<PathBuf>,
    pub explicit_files: HashSet<PathBuf>,
    pub target_dirs: HashSet<PathBuf>,
    pub dynamic_watches: HashSet<PathBuf>,
    pub files: BTreeMap<PathBuf, TrackedFile>,
    pub exited_at: Option<Instant>,
    pub dirty: bool,
}

impl TrackedSession {
    pub fn watch_candidates(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        for d in &self.target_dirs {
            if is_watchable_dir(d) {
                dirs.push(d.clone());
            }
        }
        if let Some(ref cwd) = self.cwd {
            if is_watchable_dir(cwd) && !dirs.contains(cwd) {
                dirs.push(cwd.clone());
            }
        }
        dirs
    }

    pub fn is_alive(&mut self) -> bool {
        self.tracked_pids
            .retain(|&pid, &mut start_time| is_pid_alive(pid, start_time));
        !self.tracked_pids.is_empty()
    }

    pub fn apply_metadata_summary(&mut self) {
        let mut created = Vec::new();
        let mut modified = Vec::new();
        let mut attrs = Vec::new();

        for (path, info) in &self.files {
            let path_str = sanitize_string(&path.to_string_lossy());
            match info.kind {
                FileChangeKind::Created => created.push(path_str),
                FileChangeKind::Modified => modified.push(path_str),
                FileChangeKind::AttributesChanged => attrs.push(path_str),
                FileChangeKind::Deleted => {}
            }
        }

        let created_total = created.len();
        let modified_total = modified.len();
        let attrs_total = attrs.len();
        let truncated = created_total > MAX_METADATA_FILES_PER_KIND
            || modified_total > MAX_METADATA_FILES_PER_KIND
            || attrs_total > MAX_METADATA_FILES_PER_KIND;

        created.truncate(MAX_METADATA_FILES_PER_KIND);
        modified.truncate(MAX_METADATA_FILES_PER_KIND);
        attrs.truncate(MAX_METADATA_FILES_PER_KIND);

        if let Some(obj) = self.record.metadata.as_object_mut() {
            obj.insert("file_tracking_enabled".into(), json!(true));
            obj.insert(
                "tracked_files_count".into(),
                json!(created_total + modified_total + attrs_total),
            );
            obj.insert("created_files_count".into(), json!(created_total));
            obj.insert("modified_files_count".into(), json!(modified_total));
            obj.insert("attributes_changed_files_count".into(), json!(attrs_total));
            obj.insert("created_files".into(), json!(created));
            obj.insert("modified_files".into(), json!(modified));
            obj.insert("attributes_changed_files".into(), json!(attrs));
            obj.insert("files_truncated".into(), json!(truncated));
        }
    }
}

/// Outcome of trying to associate a filesystem change with active sessions.
#[derive(Debug, PartialEq, Eq)]
pub enum CorrelationOutcome {
    Matched {
        session_id: Uuid,
        matched_pid: Option<u32>,
        attribution: &'static str,
        confidence: CollectionConfidence,
        observation_kind: ObservationKind,
    },
    Ambiguous {
        candidate_session_ids: Vec<Uuid>,
    },
    Unmatched {
        excluded_pkg_mgr_active: bool,
    },
}

/// Registration result returned when a new process is observed by the daemon.
#[derive(Debug, PartialEq, Eq)]
pub enum ProcessRegistration {
    /// Child process of an excluded distribution package manager; no file tracking.
    ExcludedDescendant,
    /// Child process attached to an existing tracked session.
    AttachedToSession {
        session_id: Uuid,
        new_watch_dirs: Vec<PathBuf>,
    },
    /// Root process not descended from any tracked or excluded session.
    NewRoot,
}

/// Coordinates active file-tracking sessions and excluded package-manager processes.
pub struct FileTracker {
    pub active_sessions: Vec<TrackedSession>,
    pub excluded_pids: HashMap<u32, Option<u64>>,
    pub ignored_paths: HashSet<PathBuf>,
}

impl FileTracker {
    pub fn new(ignored_paths: HashSet<PathBuf>) -> Self {
        Self {
            active_sessions: Vec::new(),
            excluded_pids: HashMap::new(),
            ignored_paths,
        }
    }

    pub fn has_active_sessions(&self) -> bool {
        !self.active_sessions.is_empty()
    }

    /// Checks whether a newly observed process belongs to an excluded package manager
    /// or an already-active tracked session.
    pub fn check_parent(
        &mut self,
        pid: u32,
        ppid: Option<u32>,
        comm: &str,
        cmdline: &[String],
        cwd: Option<&Path>,
        start_time: Option<u64>,
    ) -> ProcessRegistration {
        if let Some(parent_pid) = ppid {
            if self.excluded_pids.contains_key(&parent_pid) {
                self.excluded_pids.insert(pid, start_time);
                return ProcessRegistration::ExcludedDescendant;
            }
            if let Some(session) = self
                .active_sessions
                .iter_mut()
                .find(|s| s.tracked_pids.contains_key(&parent_pid))
            {
                session.tracked_pids.insert(pid, start_time);
                session.exited_at = None;
                let hints = extract_output_hints(comm, cmdline, cwd);
                let mut new_watch_dirs = Vec::new();
                for f in hints.explicit_files {
                    session.explicit_files.insert(f);
                }
                for d in hints.target_dirs {
                    if session.target_dirs.insert(d.clone()) && is_watchable_dir(&d) {
                        new_watch_dirs.push(d);
                    }
                }
                return ProcessRegistration::AttachedToSession {
                    session_id: session.record.id,
                    new_watch_dirs,
                };
            }
        }
        ProcessRegistration::NewRoot
    }

    /// Records a newly started excluded distribution package manager process.
    pub fn register_excluded_package_manager(&mut self, pid: u32, start_time: Option<u64>) {
        self.excluded_pids.insert(pid, start_time);
    }

    /// Starts tracking created/edited files for a new non-package-manager session.
    /// Returns candidate directories to watch dynamically.
    #[allow(clippy::too_many_arguments)]
    pub fn register_tracked_session(
        &mut self,
        record: SessionRecord,
        category: &'static str,
        root_pid: u32,
        root_start_time: Option<u64>,
        comm: &str,
        cmdline: &[String],
        cwd: Option<PathBuf>,
    ) -> Vec<PathBuf> {
        let hints = extract_output_hints(comm, cmdline, cwd.as_deref());
        let mut tracked_pids = HashMap::new();
        tracked_pids.insert(root_pid, root_start_time);

        let session = TrackedSession {
            record,
            category,
            root_pid,
            root_start_time,
            tracked_pids,
            cwd,
            explicit_files: hints.explicit_files,
            target_dirs: hints.target_dirs,
            dynamic_watches: HashSet::new(),
            files: BTreeMap::new(),
            exited_at: None,
            dirty: false,
        };
        let watch_dirs = session.watch_candidates();
        self.active_sessions.push(session);
        watch_dirs
    }

    /// Marks a dynamic watch directory as owned by the given active session.
    pub fn record_dynamic_watch(&mut self, session_id: Uuid, dir: PathBuf) {
        if let Some(session) = self
            .active_sessions
            .iter_mut()
            .find(|s| s.record.id == session_id)
        {
            session.dynamic_watches.insert(dir);
        }
    }

    /// Returns a snapshot of open file targets for all PIDs belonging to active tracked sessions.
    pub fn collect_open_fd_targets(&self) -> HashMap<u32, HashSet<PathBuf>> {
        let mut map = HashMap::new();
        for session in &self.active_sessions {
            for &pid in session.tracked_pids.keys() {
                let targets = read_open_fd_targets(pid);
                if !targets.is_empty() {
                    map.insert(pid, targets);
                }
            }
        }
        map
    }

    /// Correlates a filesystem event to an active non-package-manager session.
    pub fn correlate_file_change(
        &self,
        path: &Path,
        is_static_watch_root: bool,
        fd_targets_by_pid: &HashMap<u32, HashSet<PathBuf>>,
    ) -> CorrelationOutcome {
        let norm = normalize_path(path);
        let excluded_pkg_mgr_active = !self.excluded_pids.is_empty();

        if self.active_sessions.is_empty() {
            return CorrelationOutcome::Unmatched {
                excluded_pkg_mgr_active,
            };
        }

        // 1. Direct open file descriptor match via /proc/<pid>/fd
        let mut fd_matches = Vec::new();
        for session in &self.active_sessions {
            for &pid in session.tracked_pids.keys() {
                if fd_targets_by_pid
                    .get(&pid)
                    .is_some_and(|targets| targets.contains(&norm))
                {
                    fd_matches.push((session.record.id, pid));
                    break;
                }
            }
        }
        if fd_matches.len() == 1 {
            let (session_id, pid) = fd_matches[0];
            return CorrelationOutcome::Matched {
                session_id,
                matched_pid: Some(pid),
                attribution: "proc_fd",
                confidence: CollectionConfidence::High,
                observation_kind: ObservationKind::Direct,
            };
        } else if fd_matches.len() > 1 {
            return CorrelationOutcome::Ambiguous {
                candidate_session_ids: fd_matches.into_iter().map(|(id, _)| id).collect(),
            };
        }

        // 2. Explicit command-line output file match (e.g. `curl -o /path`, `wget -O /path`)
        let hint_matches: Vec<Uuid> = self
            .active_sessions
            .iter()
            .filter(|s| s.explicit_files.contains(&norm))
            .map(|s| s.record.id)
            .collect();
        if hint_matches.len() == 1 {
            return CorrelationOutcome::Matched {
                session_id: hint_matches[0],
                matched_pid: None,
                attribution: "command_output_hint",
                confidence: CollectionConfidence::High,
                observation_kind: ObservationKind::Inferred,
            };
        } else if hint_matches.len() > 1 {
            return CorrelationOutcome::Ambiguous {
                candidate_session_ids: hint_matches,
            };
        }

        // 3. Target directory or session cwd match (direct children for cwd to avoid
        // matching unrelated files deep under $HOME or /).
        let dir_matches: Vec<Uuid> = self
            .active_sessions
            .iter()
            .filter(|s| {
                s.target_dirs
                    .iter()
                    .any(|d| d != Path::new("/") && norm.starts_with(d))
                    || s.cwd.as_ref().is_some_and(|c| {
                        c != Path::new("/") && norm.parent().is_some_and(|p| p == c.as_path())
                    })
            })
            .map(|s| s.record.id)
            .collect();
        if dir_matches.len() == 1 {
            return CorrelationOutcome::Matched {
                session_id: dir_matches[0],
                matched_pid: None,
                attribution: "session_directory_watch",
                confidence: CollectionConfidence::Medium,
                observation_kind: ObservationKind::Inferred,
            };
        } else if dir_matches.len() > 1 {
            return CorrelationOutcome::Ambiguous {
                candidate_session_ids: dir_matches,
            };
        }

        // 4. Static install root while a single tracked session is active and no distro pkg manager runs
        if is_static_watch_root && self.active_sessions.len() == 1 && !excluded_pkg_mgr_active {
            return CorrelationOutcome::Matched {
                session_id: self.active_sessions[0].record.id,
                matched_pid: None,
                attribution: "active_session_window",
                confidence: CollectionConfidence::Medium,
                observation_kind: ObservationKind::Inferred,
            };
        }

        if self.active_sessions.len() > 1 && is_static_watch_root {
            return CorrelationOutcome::Ambiguous {
                candidate_session_ids: self.active_sessions.iter().map(|s| s.record.id).collect(),
            };
        }

        CorrelationOutcome::Unmatched {
            excluded_pkg_mgr_active,
        }
    }

    /// Records a correlated created/edited file event, upserts the session artifact,
    /// and writes supporting evidence.
    #[allow(clippy::too_many_arguments)]
    pub fn record_session_file_change(
        &mut self,
        db: &Database,
        session_id: Uuid,
        path: &Path,
        kind: FileChangeKind,
        meta: &EntryMetadata,
        matched_pid: Option<u32>,
        attribution: &'static str,
        confidence: CollectionConfidence,
        observation_kind: ObservationKind,
        observer_pid: u32,
        dir: Option<&Path>,
    ) -> bool {
        let now = Utc::now();
        let norm = normalize_path(path);

        let mut recorded_event = false;
        let event = Event {
            id: Uuid::new_v4(),
            timestamp: now,
            event_type: kind.event_type(),
            pid: matched_pid.unwrap_or(0),
            ppid: None,
            uid: unsafe { libc::getuid() },
            euid: unsafe { libc::geteuid() },
            executable_path: norm.clone(),
            arguments: Vec::new(),
            working_directory: dir.map(Path::to_path_buf),
            target_path: Some(norm.clone()),
            destination_path: None,
            backend: MonitoringBackendType::Inotify,
            confidence,
            observation_kind,
            session_id: Some(session_id),
            metadata: json!({
                "change_kind": kind.as_str(),
                "entry_kind": meta.entry_kind,
                "is_executable": meta.is_executable,
                "size_bytes": meta.size_bytes,
                "permissions": meta.permissions,
                "actor_known": matched_pid.is_some(),
                "observer_pid": observer_pid,
                "attribution_method": attribution,
                "monitored_dir": dir.map(|d| d.to_string_lossy().to_string()),
            }),
        };

        if let Err(e) = db.insert_event(&event) {
            tracing::error!("Failed to record session file event: {}", e);
        } else {
            recorded_event = true;
        }

        if !kind.is_tracked_edit_or_create() {
            return recorded_event;
        }

        let Some(session) = self
            .active_sessions
            .iter_mut()
            .find(|s| s.record.id == session_id)
        else {
            return recorded_event;
        };

        let effective_kind;
        let should_insert_evidence;
        if let Some(existing) = session.files.get_mut(&norm) {
            if kind.priority() > existing.kind.priority() {
                existing.kind = kind;
            }
            existing.entry_kind = meta.entry_kind;
            if meta.size_bytes.is_some() {
                existing.size_bytes = meta.size_bytes;
            }
            if meta.permissions.is_some() {
                existing.permissions = meta.permissions;
            }
            existing.last_seen = now;
            if confidence > existing.confidence {
                existing.confidence = confidence;
                existing.attribution = attribution;
                existing.observation_kind = observation_kind;
            }
            effective_kind = existing.kind;
            should_insert_evidence = existing
                .evidence_kind
                .is_none_or(|prev| effective_kind.priority() > prev.priority());
            if should_insert_evidence {
                existing.evidence_kind = Some(effective_kind);
            }
        } else {
            effective_kind = kind;
            should_insert_evidence = true;
            session.files.insert(
                norm.clone(),
                TrackedFile {
                    path: norm.clone(),
                    kind,
                    entry_kind: meta.entry_kind,
                    size_bytes: meta.size_bytes,
                    permissions: meta.permissions,
                    first_seen: now,
                    last_seen: now,
                    attribution,
                    confidence,
                    observation_kind,
                    evidence_kind: Some(kind),
                },
            );
        }

        let artifact = ArtifactRecord {
            id: Uuid::new_v4(),
            installation_id: None,
            session_id,
            path: norm.clone(),
            file_type: effective_kind.artifact_file_type(meta.entry_kind),
            sha256: None,
            permissions: meta.permissions,
            size_bytes: meta.size_bytes,
            created_at: now,
        };
        if let Err(e) = db.upsert_session_artifact(&artifact) {
            tracing::error!("Failed to persist session artifact: {}", e);
        }

        if should_insert_evidence {
            let verb = match effective_kind {
                FileChangeKind::Created => "Created",
                FileChangeKind::Modified => "Modified",
                FileChangeKind::AttributesChanged => "Updated attributes on",
                FileChangeKind::Deleted => "Deleted",
            };
            let ev_record = EvidenceRecord {
                id: Uuid::new_v4(),
                session_id,
                timestamp: now,
                category: effective_kind.evidence_category().to_string(),
                description: format!("{} {}", verb, sanitize_string(&norm.to_string_lossy())),
                raw_data: json!({
                    "path": sanitize_string(&norm.to_string_lossy()),
                    "change_kind": effective_kind.as_str(),
                    "entry_kind": meta.entry_kind,
                    "size_bytes": meta.size_bytes,
                    "permissions": meta.permissions,
                    "attribution_method": attribution,
                    "actor_known": matched_pid.is_some(),
                    "actor_pid": matched_pid,
                }),
                confidence,
            };
            if let Err(e) = db.insert_evidence(&ev_record) {
                tracing::error!("Failed to persist session evidence: {}", e);
            }
        }

        session.dirty = true;
        recorded_event
    }

    /// Persists updated file-tracking metadata for any modified active sessions.
    pub fn flush_dirty_sessions(&mut self, db: &Database) {
        for session in &mut self.active_sessions {
            if session.dirty {
                session.apply_metadata_summary();
                if let Err(e) = db.update_session(&session.record) {
                    tracing::error!(
                        "Failed to update session {} metadata: {}",
                        session.record.id,
                        e
                    );
                } else {
                    session.dirty = false;
                }
            }
        }
    }

    /// Checks active and excluded PIDs for exit, captures any explicit command output files
    /// that finished before a dynamic watch could attach, finalizes completed sessions after
    /// `grace_period`, and returns dynamic watch directories that are no longer needed.
    pub fn reconcile_processes(
        &mut self,
        db: &Database,
        grace_period: Duration,
        observer_pid: u32,
    ) -> (u64, Vec<PathBuf>) {
        self.excluded_pids
            .retain(|&pid, &mut start_time| is_pid_alive(pid, start_time));

        let now_instant = Instant::now();
        let mut events_added = 0u64;
        let mut finished_indices = Vec::new();
        let mut finished_watches = Vec::new();

        for (idx, session) in self.active_sessions.iter_mut().enumerate() {
            if session.is_alive() {
                session.exited_at = None;
                continue;
            }
            let exited_at = *session.exited_at.get_or_insert(now_instant);
            if now_instant.duration_since(exited_at) >= grace_period {
                finished_indices.push(idx);
            }
        }

        // Check explicit output file hints for sessions about to finalize, catching files
        // written by fast commands before a dynamic inotify watch was installed.
        let mut hint_records = Vec::new();
        for &idx in &finished_indices {
            let session = &self.active_sessions[idx];
            let session_start = SystemTime::from(session.record.started_at)
                .checked_sub(Duration::from_secs(1))
                .unwrap_or(SystemTime::UNIX_EPOCH);
            for path in &session.explicit_files {
                if session.files.contains_key(path) || should_ignore_path(path, &self.ignored_paths)
                {
                    continue;
                }
                if !path.exists() {
                    continue;
                }
                let meta = read_entry_metadata(path);
                let touched_during_session = meta.modified_at.is_some_and(|m| m >= session_start)
                    || meta.created_at.is_some_and(|c| c >= session_start);
                if touched_during_session {
                    let kind = if meta.created_at.is_some_and(|c| c >= session_start) {
                        FileChangeKind::Created
                    } else {
                        FileChangeKind::Modified
                    };
                    hint_records.push((session.record.id, path.clone(), kind, meta));
                }
            }
        }

        for (session_id, path, kind, meta) in hint_records {
            if self.record_session_file_change(
                db,
                session_id,
                &path,
                kind,
                &meta,
                None,
                "post_exit_output_hint",
                CollectionConfidence::Medium,
                ObservationKind::Inferred,
                observer_pid,
                path.parent(),
            ) {
                events_added += 1;
            }
        }

        for idx in finished_indices.into_iter().rev() {
            let mut session = self.active_sessions.remove(idx);
            session.record.status = "completed".to_string();
            session.record.completed_at = Some(Utc::now());
            session.apply_metadata_summary();
            if let Some(obj) = session.record.metadata.as_object_mut() {
                obj.insert("completion_reason".into(), json!("processes_exited"));
                obj.insert("exit_status_observed".into(), json!(false));
            }
            if let Err(e) = db.update_session(&session.record) {
                tracing::error!("Failed to finalize session {}: {}", session.record.id, e);
            }
            finished_watches.extend(session.dynamic_watches);
        }

        // Only release dynamic watches no longer referenced by any remaining active session.
        let still_needed: HashSet<PathBuf> = self
            .active_sessions
            .iter()
            .flat_map(|s| s.dynamic_watches.iter().cloned())
            .collect();
        let releasable: Vec<PathBuf> = finished_watches
            .into_iter()
            .filter(|d| !still_needed.contains(d))
            .collect();

        (events_added, releasable)
    }

    /// Flushes and marks all still-active sessions as interrupted during daemon shutdown.
    pub fn finalize_all_on_shutdown(&mut self, db: &Database) {
        let now = Utc::now();
        for mut session in self.active_sessions.drain(..) {
            session.record.status = "interrupted".to_string();
            session.record.completed_at = Some(now);
            session.apply_metadata_summary();
            if let Some(obj) = session.record.metadata.as_object_mut() {
                obj.insert("completion_reason".into(), json!("daemon_shutdown"));
                obj.insert("exit_status_observed".into(), json!(false));
            }
            if let Err(e) = db.update_session(&session.record) {
                tracing::error!(
                    "Failed to mark session {} interrupted: {}",
                    session.record.id,
                    e
                );
            }
        }
    }

    /// Counts how many dynamic watches are currently tracked across active sessions.
    pub fn dynamic_watch_count(&self) -> usize {
        self.active_sessions
            .iter()
            .flat_map(|s| s.dynamic_watches.iter())
            .collect::<HashSet<_>>()
            .len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use installmon_core::provenance::{InstallationScope, WorkflowClassification};

    fn make_session(id: Uuid, cmd: &str, category: &'static str) -> SessionRecord {
        SessionRecord {
            id,
            started_at: Utc::now(),
            completed_at: None,
            status: "active".into(),
            scope: InstallationScope::User,
            root_pid: Some(100),
            initiating_command: Some(cmd.into()),
            classification: WorkflowClassification::KnownWorkflow,
            confidence: CollectionConfidence::High,
            installer_identity: Some(cmd.split_whitespace().next().unwrap_or("cmd").into()),
            metadata: json!({ "category": category, "file_tracking_enabled": true }),
        }
    }

    #[test]
    fn test_classify_inotify_mask_decodes_actions() {
        assert_eq!(
            classify_inotify_mask(AddWatchFlags::IN_CREATE),
            Some(FileChangeKind::Created)
        );
        assert_eq!(
            classify_inotify_mask(AddWatchFlags::IN_MOVED_TO),
            Some(FileChangeKind::Created)
        );
        assert_eq!(
            classify_inotify_mask(AddWatchFlags::IN_MODIFY),
            Some(FileChangeKind::Modified)
        );
        assert_eq!(
            classify_inotify_mask(AddWatchFlags::IN_CLOSE_WRITE),
            Some(FileChangeKind::Modified)
        );
        assert_eq!(
            classify_inotify_mask(AddWatchFlags::IN_ATTRIB),
            Some(FileChangeKind::AttributesChanged)
        );
        assert_eq!(
            classify_inotify_mask(AddWatchFlags::IN_DELETE),
            Some(FileChangeKind::Deleted)
        );
    }

    #[test]
    fn test_extract_output_hints_for_curl_wget_tar_install() {
        let cwd = Path::new("/tmp/work");

        let curl_o = extract_output_hints(
            "curl",
            &[
                "curl".into(),
                "-fsSL".into(),
                "-o".into(),
                "tool.bin".into(),
                "https://example.com/tool".into(),
            ],
            Some(cwd),
        );
        assert!(curl_o
            .explicit_files
            .contains(&PathBuf::from("/tmp/work/tool.bin")));
        assert!(curl_o.target_dirs.contains(&PathBuf::from("/tmp/work")));

        let curl_remote = extract_output_hints(
            "curl",
            &[
                "curl".into(),
                "-LO".into(),
                "https://example.com/archive.tar.gz?token=secret".into(),
            ],
            Some(cwd),
        );
        assert!(curl_remote
            .explicit_files
            .contains(&PathBuf::from("/tmp/work/archive.tar.gz")));

        let wget_o = extract_output_hints(
            "wget",
            &[
                "wget".into(),
                "-O".into(),
                "/opt/app/bin".into(),
                "https://example.com/app".into(),
            ],
            Some(cwd),
        );
        assert!(wget_o
            .explicit_files
            .contains(&PathBuf::from("/opt/app/bin")));
        assert!(wget_o.target_dirs.contains(&PathBuf::from("/opt/app")));

        let tar_c = extract_output_hints(
            "tar",
            &[
                "tar".into(),
                "-xzf".into(),
                "pkg.tgz".into(),
                "-C".into(),
                "/usr/local/lib/pkg".into(),
            ],
            Some(cwd),
        );
        assert!(tar_c
            .target_dirs
            .contains(&PathBuf::from("/usr/local/lib/pkg")));

        let inst = extract_output_hints(
            "install",
            &[
                "install".into(),
                "-m".into(),
                "0755".into(),
                "mybin".into(),
                "/usr/local/bin/mybin".into(),
            ],
            Some(cwd),
        );
        assert!(inst
            .explicit_files
            .contains(&PathBuf::from("/usr/local/bin/mybin")));
        assert!(inst.target_dirs.contains(&PathBuf::from("/usr/local/bin")));
    }

    #[test]
    fn test_excluded_package_manager_and_descendants_are_skipped() {
        let mut tracker = FileTracker::new(HashSet::new());
        tracker.register_excluded_package_manager(500, Some(10));

        assert_eq!(
            tracker.check_parent(501, Some(500), "dpkg", &["dpkg".into()], None, Some(11)),
            ProcessRegistration::ExcludedDescendant
        );
        assert_eq!(
            tracker.check_parent(502, Some(501), "tar", &["tar".into()], None, Some(12)),
            ProcessRegistration::ExcludedDescendant
        );
        assert_eq!(
            tracker.correlate_file_change(Path::new("/usr/local/bin/foo"), true, &HashMap::new()),
            CorrelationOutcome::Unmatched {
                excluded_pkg_mgr_active: true
            }
        );
    }

    #[test]
    fn test_created_sticky_and_persists_artifact_evidence_and_metadata() {
        let db = Database::in_memory().unwrap();
        let session_id = Uuid::new_v4();
        let rec = make_session(
            session_id,
            "curl -o /tmp/work/tool https://example.com/tool",
            "direct_download",
        );
        db.insert_session(&rec).unwrap();

        let mut tracker = FileTracker::new(HashSet::new());
        tracker.register_tracked_session(
            rec,
            "direct_download",
            100,
            Some(1),
            "curl",
            &[
                "curl".into(),
                "-o".into(),
                "/tmp/work/tool".into(),
                "https://example.com/tool".into(),
            ],
            Some(PathBuf::from("/tmp/work")),
        );

        let path = Path::new("/tmp/work/tool");
        let meta1 = EntryMetadata {
            entry_kind: "file",
            size_bytes: Some(10),
            permissions: Some(0o644),
            is_executable: false,
            modified_at: None,
            created_at: None,
        };
        let meta2 = EntryMetadata {
            entry_kind: "file",
            size_bytes: Some(42),
            permissions: Some(0o755),
            is_executable: true,
            modified_at: None,
            created_at: None,
        };

        tracker.record_session_file_change(
            &db,
            session_id,
            path,
            FileChangeKind::Created,
            &meta1,
            Some(100),
            "proc_fd",
            CollectionConfidence::High,
            ObservationKind::Direct,
            999,
            path.parent(),
        );
        tracker.record_session_file_change(
            &db,
            session_id,
            path,
            FileChangeKind::Modified,
            &meta2,
            Some(100),
            "proc_fd",
            CollectionConfidence::High,
            ObservationKind::Direct,
            999,
            path.parent(),
        );
        tracker.flush_dirty_sessions(&db);

        let artifacts = db.get_artifacts_for_session(session_id).unwrap();
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].file_type, "file:created");
        assert_eq!(artifacts[0].size_bytes, Some(42));
        assert_eq!(artifacts[0].permissions, Some(0o755));

        let evidence = db.get_evidence_for_session(session_id).unwrap();
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].category, "file_created");

        let stored = db.get_session(session_id).unwrap().unwrap();
        assert_eq!(stored.metadata["tracked_files_count"], 1);
        assert_eq!(stored.metadata["created_files_count"], 1);
        assert_eq!(stored.metadata["modified_files_count"], 0);
        assert_eq!(stored.metadata["created_files"][0], "/tmp/work/tool");
    }

    #[test]
    fn test_concurrent_sessions_avoid_false_cross_linking() {
        let mut tracker = FileTracker::new(HashSet::new());
        let s1 = Uuid::new_v4();
        let s2 = Uuid::new_v4();
        tracker.register_tracked_session(
            make_session(
                s1,
                "curl -o /tmp/a/one https://example.com/1",
                "direct_download",
            ),
            "direct_download",
            101,
            Some(1),
            "curl",
            &["curl".into(), "-o".into(), "/tmp/a/one".into()],
            Some(PathBuf::from("/tmp/a")),
        );
        tracker.register_tracked_session(
            make_session(
                s2,
                "wget -O /tmp/b/two https://example.com/2",
                "direct_download",
            ),
            "direct_download",
            102,
            Some(2),
            "wget",
            &["wget".into(), "-O".into(), "/tmp/b/two".into()],
            Some(PathBuf::from("/tmp/b")),
        );

        let fd_map = HashMap::new();
        assert_eq!(
            tracker.correlate_file_change(Path::new("/tmp/a/one"), false, &fd_map),
            CorrelationOutcome::Matched {
                session_id: s1,
                matched_pid: None,
                attribution: "command_output_hint",
                confidence: CollectionConfidence::High,
                observation_kind: ObservationKind::Inferred,
            }
        );
        assert_eq!(
            tracker.correlate_file_change(Path::new("/usr/local/bin/other"), true, &fd_map),
            CorrelationOutcome::Ambiguous {
                candidate_session_ids: vec![s1, s2],
            }
        );
    }

    #[test]
    fn test_should_ignore_daemon_files() {
        let ignored = build_ignored_paths(
            Some(Path::new("/custom/my.db")),
            Path::new("/home/u/.local/share/installmon"),
        );
        assert!(should_ignore_path(Path::new("/custom/my.db"), &ignored));
        assert!(should_ignore_path(Path::new("/custom/my.db-wal"), &ignored));
        assert!(should_ignore_path(Path::new("/custom/my.db-shm"), &ignored));
        assert!(should_ignore_path(
            Path::new("/home/u/.local/share/installmon/daemon.json"),
            &ignored
        ));
        assert!(!should_ignore_path(
            Path::new("/usr/local/bin/curl-tool"),
            &ignored
        ));
    }
}
