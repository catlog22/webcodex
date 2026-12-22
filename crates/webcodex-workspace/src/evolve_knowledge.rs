//! One subprocess boundary for authorized local and Runner project operations.

use std::env;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use webcodex_core::evolve_knowledge::{
    is_self_hosting_evolve_checkout, normalize_external_cli_path, EvolveKnowledgeOperation,
    EvolveKnowledgeResponse, EVOLVE_KNOWLEDGE_MAX_TIMEOUT_SECS,
    EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES,
};
use webcodex_process::{is_executable_file, ManagedChild};

const MAX_STDERR_BYTES: usize = 8 * 1024;
const MAX_TEXT_BYTES: usize = 192 * 1024;
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(2);

struct Installation {
    program: PathBuf,
    entry: Option<PathBuf>,
}

fn under(path: &Path, root: &Path) -> bool {
    #[cfg(windows)]
    {
        let path = normalize_external_cli_path(path).to_lowercase();
        let root = normalize_external_cli_path(root).to_lowercase();
        Path::new(&path).starts_with(root)
    }
    #[cfg(not(windows))]
    path.starts_with(root)
}

// Neither an empty/relative PATH entry nor a link to the project can supply a
// workflow program. Check both names so a link *from* the project also fails.
fn external_file(path: &Path, excluded: &[&Path]) -> Option<PathBuf> {
    if !path.is_absolute() || excluded.iter().any(|root| under(path, root)) {
        return None;
    }
    let canonical = path.canonicalize().ok()?;
    (canonical.is_file() && !excluded.iter().any(|root| under(&canonical, root)))
        .then_some(canonical)
}

fn search_dirs() -> Vec<PathBuf> {
    let dirs = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|path| path.is_absolute())
        .collect::<Vec<_>>();
    #[cfg(windows)]
    let dirs = {
        let mut dirs = dirs;
        dirs.push(PathBuf::from(r"C:\Program Files\nodejs"));
        dirs.push(PathBuf::from(r"C:\Program Files (x86)\nodejs"));
        if let Some(data) = env::var_os("APPDATA") {
            dirs.push(PathBuf::from(data).join("npm"));
        }
        dirs
    };
    dirs
}

fn resolve_cli(project: Option<&Path>, workflow: bool) -> Option<Installation> {
    let cwd = env::current_dir().ok()?.canonicalize().ok()?;
    let mut excluded = Vec::new();
    if workflow {
        if let Some(root) = project {
            excluded.push(root);
        }
        if cwd.parent().is_some() {
            excluded.push(&cwd);
        }
    }
    let dirs = search_dirs();
    let node = dirs.iter().find_map(|dir| {
        external_file(
            &dir.join(if cfg!(windows) { "node.exe" } else { "node" }),
            &excluded,
        )
        .filter(|path| is_executable_file(path))
    });
    let js = |entry: &Path| {
        let entry = external_file(entry, &excluded)?;
        if workflow && !matches!(entry.extension()?.to_str()?, "js" | "mjs" | "cjs") {
            return None;
        }
        Some(Installation {
            program: node.clone()?,
            entry: Some(entry),
        })
    };
    if let Some(entry) = env::var_os("EVOLVE_CLI_ENTRY") {
        if let Some(installed) = js(Path::new(&entry)) {
            return Some(installed);
        }
    }
    // Self-hosting checkouts and executable wrappers are supported only for
    // the existing explicit knowledge tools. Workflow requires Node permissions.
    if !workflow {
        if let Some(cli) = project.and_then(is_self_hosting_evolve_checkout) {
            if let Some(installed) = js(&cli) {
                return Some(installed);
            }
        }
    }
    for dir in &dirs {
        #[cfg(windows)]
        let binary = dir.join("evolve.exe");
        #[cfg(not(windows))]
        let binary = dir.join("evolve");
        if !workflow {
            if let Some(program) =
                external_file(&binary, &excluded).filter(|path| is_executable_file(path))
            {
                return Some(Installation {
                    program,
                    entry: None,
                });
            }
        }
        // Resolve npm's symlink on Unix or bypass the command shim on Windows.
        #[cfg(windows)]
        let entry = dir.join("node_modules/self-evolving-workflow/dist/workflow-cli.js");
        #[cfg(not(windows))]
        let entry = binary;
        if let Some(installed) = js(&entry) {
            return Some(installed);
        }
    }
    None
}

pub fn installed_cli_available() -> bool {
    resolve_cli(None, true).is_some()
}

fn permission_path(path: &Path) -> Option<String> {
    // Node treats a wildcard as permission for an entire prefix. A lossy or
    // expanded flag must never broaden access beyond the validated directory.
    path.to_str()?;
    let normalized = normalize_external_cli_path(path);
    (!normalized.contains(['*', ','])).then_some(normalized)
}

fn command_for(
    installation: Installation,
    root: &Path,
    operation: &EvolveKnowledgeOperation,
) -> Option<Command> {
    let mut command = Command::new(installation.program);
    command
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NODE_NO_WARNINGS", "1");
    #[cfg(windows)]
    for name in ["SYSTEMROOT", "WINDIR"] {
        if let Some(value) = env::var_os(name) {
            command.env(name, value);
        }
    }
    let root_arg = normalize_external_cli_path(root);
    if operation.is_workflow() {
        let entry = installation.entry.as_ref()?;
        let parent = entry.parent()?;
        let package = if parent.ends_with("dist") {
            parent.parent()?
        } else {
            parent
        };
        let project = permission_path(root)?;
        let package_arg = permission_path(package)?;
        // Session creation must not start CodeGraph/Git probes. Completion
        // commits its outbox but cannot spawn a detached memory-model worker.
        let storage = PathBuf::from(project.as_str()).join(".evolve");
        let home = storage.join("isolated-home");
        // Use only the installed package's native dependencies (e.g. Jieba).
        // No NODE_PATH, preload flags, host skill roots or child-process grant.
        command
            .current_dir(package)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("EVOLVE_SKIP_CODEGRAPH_REFRESH", "1")
            .arg("--permission")
            .arg("--allow-addons")
            .arg("--no-global-search-paths")
            .arg(format!("--allow-fs-read={package_arg}"))
            .arg(format!("--allow-fs-read={project}"));
        if !matches!(operation, EvolveKnowledgeOperation::Startup { .. }) {
            // Node needs both the directory and its children when the storage
            // directory does not exist yet. Search never writes telemetry.
            for path in [&storage, &storage.join("*")] {
                command.arg(format!("--allow-fs-write={}", path.display()));
            }
        }
    } else {
        command.current_dir(root);
        for name in [
            "PATH",
            "HOME",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "TEMP",
            "TMP",
            "TMPDIR",
            "LANG",
        ] {
            if let Some(value) = env::var_os(name) {
                command.env(name, value);
            }
        }
    }
    if let Some(entry) = installation.entry {
        command.arg(normalize_external_cli_path(&entry));
    }
    command.args(operation.build_cli_args(&root_arg));
    Some(command)
}

// Keep draining after the retained prefix fills. A child writing to both pipes
// must never block the owner waiting for exit.
type Drain = mpsc::Receiver<io::Result<(Vec<u8>, bool)>>;

fn drain(mut pipe: impl Read + Send + 'static, limit: usize) -> Drain {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 8192];
        let mut truncated = false;
        let result = loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break Ok((bytes, truncated)),
                Ok(n) => {
                    let take = n.min(limit - bytes.len());
                    bytes.extend_from_slice(&chunk[..take]);
                    truncated |= n > take;
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => break Err(error),
            }
        };
        let _ = tx.send(result);
    });
    rx
}

fn wait_for_exit(child: &mut ManagedChild, deadline: Instant) -> io::Result<ExitStatus> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn capture(
    child: &mut ManagedChild,
    deadline: Instant,
) -> io::Result<(ExitStatus, Vec<u8>, bool, Vec<u8>)> {
    let stdout = drain(
        child.child_mut().stdout.take().expect("piped stdout"),
        EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES,
    );
    let stderr = drain(
        child.child_mut().stderr.take().expect("piped stderr"),
        MAX_STDERR_BYTES * 2,
    );
    let status = wait_for_exit(child, deadline);

    // The direct child may exit while descendants still own the pipe handles.
    // Terminate them on *every* path, then bound both reaping and EOF waits.
    let cleanup = Instant::now() + CLEANUP_TIMEOUT;
    let terminated = child.terminate_tree();
    let reaped = wait_for_exit(child, cleanup);
    let remaining = || cleanup.saturating_duration_since(Instant::now());
    let exited = child.wait_tree_exit(remaining());
    let status = status?;
    terminated?;
    reaped?;
    if !exited? {
        return Err(io::ErrorKind::TimedOut.into());
    }
    let collect = |pipe: Drain| {
        pipe.recv_timeout(remaining())
            .map_err(|_| io::ErrorKind::TimedOut)
    };
    let (bytes, truncated) = collect(stdout)??;
    let (errors, _) = collect(stderr)??;
    Ok((status, bytes, truncated, errors))
}

fn failure(
    operation: &EvolveKnowledgeOperation,
    kind: &str,
    message: &str,
    started: bool,
) -> EvolveKnowledgeResponse {
    EvolveKnowledgeResponse {
        ok: false,
        action: operation.action_name().into(),
        exit_code: None,
        data: None,
        text: None,
        stderr: Some(message.into()),
        error_kind: Some(kind.into()),
        truncated: false,
        state_changed: (!started || !operation.is_mutation()).then_some(false),
    }
}

// Node's permission model does not resolve a symlink in a writable path.
// Reject linked storage, including Windows junctions, before granting access.
fn linked(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

fn check_storage_tree(directory: &Path, deadline: Instant) -> io::Result<()> {
    let mut pending = vec![directory.to_path_buf()];
    let mut remaining = 16_384usize;
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir)? {
            remaining = remaining.checked_sub(1).ok_or(io::ErrorKind::InvalidData)?;
            if Instant::now() >= deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let entry = entry?;
            let metadata = entry.metadata()?;
            if linked(&metadata) || (!metadata.is_file() && !metadata.is_dir()) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            if metadata.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    Ok(())
}

fn storage_preflight(
    root: &Path,
    operation: &EvolveKnowledgeOperation,
    deadline: Instant,
) -> Option<EvolveKnowledgeResponse> {
    let directory = root.join(".evolve");
    let unsafe_storage = || {
        failure(
            operation,
            "invalid_project_path",
            "Project Evolve storage is unavailable or unsafe.",
            false,
        )
    };
    let unmanaged = || {
        failure(
            operation,
            "evolve_unmanaged",
            "Project has no managed Evolve state.",
            false,
        )
    };
    match directory.symlink_metadata() {
        Ok(meta) if meta.is_dir() && !linked(&meta) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return match operation {
                _ if operation.is_workflow_status()
                    || matches!(
                        operation,
                        EvolveKnowledgeOperation::Startup {
                            only_managed: true,
                            ..
                        }
                    ) =>
                {
                    Some(unmanaged())
                }
                _ => None,
            };
        }
        _ => return Some(unsafe_storage()),
    }
    if operation.is_workflow_status() {
        match directory.join("workflow.db").symlink_metadata() {
            Ok(meta) if meta.is_file() && !linked(&meta) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Some(unmanaged()),
            _ => return Some(unsafe_storage()),
        }
    }
    if !matches!(operation, EvolveKnowledgeOperation::Startup { .. })
        && check_storage_tree(&directory, deadline).is_err()
    {
        return Some(unsafe_storage());
    }
    None
}

fn project_relative_paths(data: &mut serde_json::Value, root: &Path) {
    let Some(fields) = data.as_object_mut() else {
        return;
    };
    let root = normalize_external_cli_path(root);
    for key in ["run_dir", "skill_entry_path"] {
        let Some(path) = fields.remove(key) else {
            continue;
        };
        let Some(path) = path.as_str() else { continue };
        let path = Path::new(path);
        let relative = path.strip_prefix(&root).unwrap_or(path);
        if relative
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            fields.insert(
                key.into(),
                relative.to_string_lossy().replace('\\', "/").into(),
            );
        }
    }
}

/// Execute against the authorized project. Callers own Project and Session
/// admission, including the live Runner registration and write checks.
pub fn execute(
    project_root: &Path,
    operation: &EvolveKnowledgeOperation,
    timeout_secs: u64,
) -> EvolveKnowledgeResponse {
    let deadline = Instant::now()
        + Duration::from_secs(timeout_secs.clamp(1, EVOLVE_KNOWLEDGE_MAX_TIMEOUT_SECS));
    if let Err(reason) = operation.validate() {
        return failure(operation, "invalid_arguments", reason, false);
    }
    let Some(root) = project_root
        .canonicalize()
        .ok()
        .filter(|root| root.is_dir())
    else {
        return failure(
            operation,
            "invalid_project_path",
            "Project root is unavailable.",
            false,
        );
    };
    if operation.is_workflow() {
        if let Some(result) = storage_preflight(&root, operation, deadline) {
            return result;
        }
    }
    let Some(mut command) = resolve_cli(Some(&root), operation.is_workflow())
        .and_then(|installation| command_for(installation, &root, operation))
    else {
        return failure(
            operation,
            "evolve_unavailable",
            "A suitable Evolve CLI installation is unavailable.",
            false,
        );
    };
    if Instant::now() >= deadline {
        return failure(
            operation,
            "evolve_timeout",
            "Evolve command timed out before launch.",
            false,
        );
    }
    let Ok(mut child) = ManagedChild::spawn_background(&mut command) else {
        return failure(
            operation,
            "evolve_spawn_failed",
            "Failed to start the Evolve CLI.",
            false,
        );
    };
    let (status, stdout_bytes, stdout_truncated, stderr_bytes) = match capture(&mut child, deadline)
    {
        Ok(captured) => captured,
        Err(err) if err.kind() == io::ErrorKind::TimedOut => {
            return failure(
                operation,
                "evolve_timeout",
                "Evolve command timed out.",
                true,
            );
        }
        Err(_) => {
            return failure(
                operation,
                "evolve_process_failed",
                "Evolve process or output capture failed.",
                true,
            )
        }
    };
    let exit_code = status.code();
    let ok = status.success();
    let stderr_clean = if operation.is_workflow() {
        (!ok).then(|| "Evolve workflow command failed.".to_string())
    } else {
        clean_stderr(&stderr_bytes)
    };

    let raw = String::from_utf8_lossy(&stdout_bytes);
    let trimmed = raw.trim();
    let mut data = (!stdout_truncated && (!operation.is_workflow() || ok))
        .then(|| serde_json::from_slice::<serde_json::Value>(&stdout_bytes).ok())
        .flatten();
    if operation.is_workflow() {
        if let Some(value) = &mut data {
            project_relative_paths(value, &root);
        }
    }
    let (text, text_truncated) =
        if data.is_none() && !operation.is_workflow() && !trimmed.is_empty() {
            let (bounded, truncated) = truncate_utf8(trimmed, MAX_TEXT_BYTES);
            (Some(bounded), truncated)
        } else {
            (None, false)
        };
    let mut response = EvolveKnowledgeResponse {
        ok,
        action: operation.action_name().into(),
        exit_code,
        data,
        text,
        stderr: stderr_clean,
        error_kind: (!ok).then(|| "evolve_command_failed".to_string()),
        truncated: stdout_truncated || text_truncated,
        state_changed: if !operation.is_mutation() {
            Some(false)
        } else {
            ok.then_some(true)
        },
    };
    if serde_json::to_vec(&response)
        .is_ok_and(|bytes| bytes.len() > EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES)
    {
        response.data = None;
        response.text = None;
        response.truncated = true;
    }
    if response.ok && response.truncated {
        response.error_kind = Some("response_truncated".into());
    }
    if response.ok
        && operation.is_workflow()
        && !response.data.as_ref().is_some_and(|data| {
            data.is_object() || (operation.is_workflow_status() && data.is_array())
        })
    {
        response.ok = false;
        response.data = None;
        response
            .error_kind
            .get_or_insert_with(|| "invalid_evolve_response".into());
        response.stderr = Some("Evolve returned an incomplete workflow response.".into());
    }
    response
}

fn clean_stderr(raw: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(raw);
    let filtered: Vec<&str> = text
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty()
                && !trimmed.contains("ExperimentalWarning: SQLite is an experimental feature")
                && !trimmed.starts_with("(Use `node --trace-warnings")
        })
        .collect();
    if filtered.is_empty() {
        return None;
    }
    let joined = filtered.join("\n");
    if joined.len() <= MAX_STDERR_BYTES {
        Some(joined)
    } else {
        let mut end = MAX_STDERR_BYTES;
        while !joined.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        Some(format!("{}...", &joined[..end]))
    }
}

fn truncate_utf8(input: &str, max_bytes: usize) -> (String, bool) {
    if input.len() <= max_bytes {
        return (input.to_string(), false);
    }
    let mut end = max_bytes;
    while !input.is_char_boundary(end) && end > 0 {
        end -= 1;
    }
    (input[..end].to_string(), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use webcodex_core::evolve_knowledge::{
        EvolveSessionOperation, EvolveStepChange, EvolveWorkflowCommand,
    };

    const SESSION: &str = "wc_sess_0123456789abcdef0123456789abcdef";

    fn startup(only_managed: bool) -> EvolveKnowledgeOperation {
        EvolveKnowledgeOperation::Startup {
            query: "planner".into(),
            only_managed,
        }
    }

    #[test]
    fn rejects_project_installs_and_relative_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let checkout = root.join("dist/workflow-cli.js");
        std::fs::create_dir_all(checkout.parent().unwrap()).unwrap();
        std::fs::write(&checkout, "untrusted").unwrap();
        assert!(external_file(&checkout, &[&root]).is_none());
        assert!(external_file(Path::new("Cargo.toml"), &[]).is_none());
        assert!(external_file(&checkout, &[]).is_some());
        #[cfg(unix)]
        {
            let bin = tempfile::tempdir().unwrap();
            let link = bin.path().join("evolve");
            std::os::unix::fs::symlink(&checkout, &link).unwrap();
            assert!(external_file(&link, &[&root]).is_none());
            std::os::unix::fs::symlink(bin.path(), root.join("runs")).unwrap();
            assert!(check_storage_tree(&root, Instant::now() + CLEANUP_TIMEOUT).is_err());
        }
    }

    #[test]
    fn startup_is_read_only_and_has_no_host_credentials() {
        let tmp = tempfile::tempdir().unwrap();
        let cmd = command_for(
            Installation {
                program: PathBuf::from("node"),
                entry: Some(tmp.path().join("installed/dist/workflow-cli.js")),
            },
            tmp.path(),
            &startup(true),
        )
        .unwrap();
        let args: Vec<_> = cmd.get_args().map(|arg| arg.to_string_lossy()).collect();
        assert!(args.iter().any(|arg| arg == "--permission"));
        assert!(!args
            .iter()
            .any(|arg| arg.starts_with("--allow-fs-write")
                || arg.starts_with("--allow-child-process")));
        assert!(args.windows(2).any(|args| args == ["--scope", "project"]));
        assert!(args.windows(2).any(|args| args == ["--from", "kb"]));
        assert!(cmd.get_envs().all(|(key, _)| matches!(
            key.to_str().unwrap(),
            "NODE_NO_WARNINGS"
                | "HOME"
                | "USERPROFILE"
                | "EVOLVE_SKIP_CODEGRAPH_REFRESH"
                | "SYSTEMROOT"
                | "WINDIR"
        )));
    }

    #[test]
    fn unmanaged_preflight_never_initializes_a_project() {
        let tmp = tempfile::tempdir().unwrap();
        let status = EvolveKnowledgeOperation::session_status(SESSION.into());
        for op in [&startup(true), &status] {
            let result = execute(tmp.path(), op, 1);
            assert_eq!(result.error_kind.as_deref(), Some("evolve_unmanaged"));
            assert_eq!(result.state_changed, Some(false));
        }
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
        std::fs::create_dir(tmp.path().join(".evolve")).unwrap();
        assert_eq!(
            execute(tmp.path(), &status, 1).error_kind.as_deref(),
            Some("evolve_unmanaged")
        );
    }

    #[test]
    fn workflow_packet_only_returns_relative_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("project");
        let mut value = serde_json::json!({
            "run_dir": root.join(".evolve/runs/run-001"),
            "skill_entry_path": tmp.path().join("SKILL.md")
        });
        project_relative_paths(&mut value, &root);
        assert_eq!(
            value,
            serde_json::json!({"run_dir": ".evolve/runs/run-001"})
        );
    }

    #[test]
    #[ignore = "requires the installed Evolve CLI and Node"]
    fn installed_evolve_knowledge_session_lifecycle() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert_eq!(
            execute(root, &startup(true), 20).error_kind.as_deref(),
            Some("evolve_unmanaged")
        );
        let run = |operation| {
            let result = execute(root, &operation, 20);
            assert!(
                result.ok,
                "{} failed: {:?}",
                result.action, result.error_kind
            );
            result.data.expect("structured CLI output")
        };
        let fresh = run(startup(false));
        assert_eq!(fresh["mode"], "context");
        assert_eq!(std::fs::read_dir(root).unwrap().count(), 0);
        std::fs::create_dir(root.join(".evolve")).unwrap();
        let context = run(startup(true));
        assert_eq!(context["mode"], "context");
        assert_eq!(std::fs::read_dir(root.join(".evolve")).unwrap().count(), 0);

        let skill = root.join("skills/ew-orchestrate/steps/ew-plan");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(
            skill.join("SKILL.md"),
            "---\nname: ew-plan\ndescription: Test planning step.\n---\nTest only.\n",
        )
        .unwrap();
        let session = |operation| {
            run(EvolveKnowledgeOperation::Session {
                session_id: SESSION.into(),
                operation,
            })
        };
        let created = session(EvolveSessionOperation::Create {
            request_id: "create".into(),
            objective: "Check isolated project".into(),
            definition_of_done: None,
            chain: vec![EvolveWorkflowCommand::Plan],
        });
        assert_eq!(created["session_id"], SESSION);
        let status = || run(EvolveKnowledgeOperation::session_status(SESSION.into()));
        let open = status();
        assert_eq!(open["status"], "open");
        let skipped = session(EvolveSessionOperation::Step {
            request_id: "skip".into(),
            expected_orchestration_revision: open["orchestration_revision"].as_u64().unwrap(),
            step_id: "ew-plan-1".into(),
            change: EvolveStepChange::Delete {
                evidence: vec!["test:verified".into()],
            },
        });
        let completed = session(EvolveSessionOperation::Complete {
            request_id: "complete".into(),
            expected_orchestration_revision: skipped["orchestration_revision"].as_u64().unwrap(),
        });
        assert_eq!(completed["status"], "completed");
        assert_eq!(status()["status"], "completed");
    }
}
