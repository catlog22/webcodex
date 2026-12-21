//! Runner-owned execution of `self-evolving-workflow` (`evolve`) knowledge
//! governance commands bound to an authoritative registered Project root.

use super::config::RunnerPolicy;
use super::output::CommandResult;
use super::projects::find_project_shell_context_by_id;
use super::shell::cwd_allowed;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use webcodex_core::evolve_knowledge::{
    is_self_hosting_evolve_checkout, normalize_external_cli_path, EvolveKnowledgeRequest,
    EvolveKnowledgeResponse, EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES,
};

const MAX_STDERR_BYTES: usize = 8 * 1024;
const MAX_TEXT_BYTES: usize = 192 * 1024;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct ResolvedEvolveCommand {
    program: PathBuf,
    prefix_args: Vec<String>,
}

fn serialize_command_result(started: Instant, response: &EvolveKnowledgeResponse) -> CommandResult {
    let mut encoded = serde_json::to_string(response).unwrap_or_else(|_| {
        r#"{"ok":false,"action":"unknown","error_kind":"evolve_serialization_failed","truncated":false}"#.to_string()
    });
    if encoded.len() > EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES {
        let fallback = EvolveKnowledgeResponse {
            ok: response.ok,
            action: response.action.clone(),
            exit_code: response.exit_code,
            data: None,
            text: Some(
                "Evolve knowledge output exceeded the bounded response limit; narrow the query with --limit, --task, --path, or --format compact."
                    .to_string(),
            ),
            stderr: response.stderr.clone(),
            error_kind: if response.ok {
                Some("response_truncated".to_string())
            } else {
                response.error_kind.clone()
            },
            truncated: true,
            state_changed: response.state_changed,
        };
        encoded = serde_json::to_string(&fallback).expect("fallback serialization is infallible");
    }
    CommandResult {
        exit_code: Some(0),
        stdout: Some(encoded),
        stderr: None,
        duration_ms: Some(started.elapsed().as_millis() as u64),
        error: None,
    }
}

fn pre_execution_error(
    started: Instant,
    action: &str,
    error_kind: &str,
    message: &str,
) -> CommandResult {
    serialize_command_result(
        started,
        &EvolveKnowledgeResponse {
            ok: false,
            action: action.to_string(),
            exit_code: None,
            data: None,
            text: None,
            stderr: Some(message.to_string()),
            error_kind: Some(error_kind.to_string()),
            truncated: false,
            state_changed: Some(false),
        },
    )
}

fn resolve_node_executable() -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        if let Some(found) = super::util::find_executable_in_path("node", &path_var) {
            return Some(found);
        }
    }
    #[cfg(windows)]
    {
        for candidate in [
            r"C:\Program Files\nodejs\node.exe",
            r"C:\Program Files (x86)\nodejs\node.exe",
        ] {
            let path = PathBuf::from(candidate);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn resolve_evolve_command(project_root: Option<&Path>) -> Option<ResolvedEvolveCommand> {
    if let Ok(entry) = std::env::var("EVOLVE_CLI_ENTRY") {
        let entry_path = PathBuf::from(entry.trim());
        if entry_path.is_file() {
            if let Some(node) = resolve_node_executable() {
                return Some(ResolvedEvolveCommand {
                    program: node,
                    prefix_args: vec![normalize_external_cli_path(&entry_path)],
                });
            }
        }
    }

    if let Some(local_cli) = project_root.and_then(is_self_hosting_evolve_checkout) {
        if let Some(node) = resolve_node_executable() {
            return Some(ResolvedEvolveCommand {
                program: node,
                prefix_args: vec![normalize_external_cli_path(&local_cli)],
            });
        }
    }

    #[cfg(windows)]
    {
        if let Some(node) = resolve_node_executable() {
            // Prefer invoking the underlying JS entrypoint directly via `node.exe`
            // (`shell = false`) so npm `.cmd`/`.ps1` shims never introduce shell
            // quoting or UTF-8 argument corruption on Windows.
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    let exe = dir.join("evolve.exe");
                    if exe.is_file() {
                        return Some(ResolvedEvolveCommand {
                            program: exe,
                            prefix_args: Vec::new(),
                        });
                    }
                    let has_shim =
                        dir.join("evolve.cmd").is_file() || dir.join("evolve.ps1").is_file();
                    if has_shim {
                        let js = dir
                            .join("node_modules")
                            .join("self-evolving-workflow")
                            .join("dist")
                            .join("workflow-cli.js");
                        if js.is_file() {
                            return Some(ResolvedEvolveCommand {
                                program: node,
                                prefix_args: vec![js.to_string_lossy().into_owned()],
                            });
                        }
                    }
                }
            }
            if let Ok(appdata) = std::env::var("APPDATA") {
                let js = PathBuf::from(appdata)
                    .join("npm")
                    .join("node_modules")
                    .join("self-evolving-workflow")
                    .join("dist")
                    .join("workflow-cli.js");
                if js.is_file() {
                    return Some(ResolvedEvolveCommand {
                        program: node,
                        prefix_args: vec![js.to_string_lossy().into_owned()],
                    });
                }
            }
        }
        None
    }

    #[cfg(not(windows))]
    {
        std::env::var_os("PATH")
            .and_then(|path_var| super::util::find_executable_in_path("evolve", &path_var))
            .map(|program| ResolvedEvolveCommand {
                program,
                prefix_args: Vec::new(),
            })
    }
}

fn drain_bounded<R: Read + Send + 'static>(
    mut reader: R,
    limit: usize,
) -> thread::JoinHandle<(Vec<u8>, bool)> {
    thread::spawn(move || {
        let mut out = Vec::new();
        let mut truncated = false;
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if out.len() < limit {
                        let remaining = limit - out.len();
                        let take = n.min(remaining);
                        out.extend_from_slice(&buf[..take]);
                        if take < n {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
                Err(_) => break,
            }
        }
        (out, truncated)
    })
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

pub(crate) fn handle_evolve_knowledge_request(
    policy: &RunnerPolicy,
    project_registry_dir: &Path,
    request: &EvolveKnowledgeRequest,
) -> CommandResult {
    let started = Instant::now();
    let action = request.operation.action_name();
    if let Err(reason) = request.validate() {
        return pre_execution_error(started, action, "invalid_arguments", reason);
    }

    let Some(project) = find_project_shell_context_by_id(project_registry_dir, &request.project_id)
    else {
        return pre_execution_error(
            started,
            action,
            "unknown_project",
            "Target Project is not registered on this Runner.",
        );
    };

    if request.operation.is_mutation() && !project.allow_patch {
        return pre_execution_error(
            started,
            action,
            "project_read_only",
            "Target Project does not allow mutations (allow_patch=false).",
        );
    }

    let project_root = PathBuf::from(&project.path);
    if !project_root.is_dir() {
        return pre_execution_error(
            started,
            action,
            "invalid_project_path",
            "Registered Project root directory does not exist on this Runner.",
        );
    }
    if cwd_allowed(policy, &project_root).is_err() {
        return pre_execution_error(
            started,
            action,
            "project_path_denied",
            "Registered Project root is outside Runner allowed roots.",
        );
    }

    let Some(resolved_cmd) = resolve_evolve_command(Some(&project_root)) else {
        return pre_execution_error(
            started,
            action,
            "evolve_unavailable",
            "The `evolve` CLI (self-evolving-workflow) is not installed or not resolvable on this Runner.",
        );
    };

    let root_str = normalize_external_cli_path(&project_root);
    let cli_args = request.operation.build_cli_args(&root_str);

    let mut command = Command::new(&resolved_cmd.program);
    command
        .args(&resolved_cmd.prefix_args)
        .args(&cli_args)
        .current_dir(&project_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NODE_NO_WARNINGS", "1")
        .env_remove("WEBCODEX_TOKEN")
        .env_remove("WEBCODEX_PAT")
        .env_remove("WEBCODEX_RUNNER_TOKEN")
        .env_remove("WEBCODEX_ADMIN_TOKEN")
        .env_remove("WEBCODEX_SERVER_TOKEN");

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return pre_execution_error(
                started,
                action,
                "evolve_spawn_failed",
                &format!("Failed to start evolve CLI: {error}"),
            );
        }
    };

    let stdout_handle = child
        .stdout
        .take()
        .map(|pipe| drain_bounded(pipe, EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES));
    let stderr_handle = child
        .stderr
        .take()
        .map(|pipe| drain_bounded(pipe, MAX_STDERR_BYTES * 2));

    let deadline = Instant::now() + Duration::from_secs(request.effective_timeout_secs());
    let mut timed_out = false;
    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                break None;
            }
        }
    };

    let (stdout_bytes, stdout_truncated) = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let (stderr_bytes, _) = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    let stderr_clean = clean_stderr(&stderr_bytes);
    if timed_out {
        return serialize_command_result(
            started,
            &EvolveKnowledgeResponse {
                ok: false,
                action: action.to_string(),
                exit_code: None,
                data: None,
                text: None,
                stderr: Some(
                    stderr_clean.unwrap_or_else(|| "evolve command timed out".to_string()),
                ),
                error_kind: Some("evolve_timeout".to_string()),
                truncated: stdout_truncated,
                state_changed: if request.operation.is_mutation() {
                    None
                } else {
                    Some(false)
                },
            },
        );
    }

    let exit_code = exit_status.and_then(|s| s.code());
    let ok = exit_code == Some(0);
    let stdout_str = String::from_utf8_lossy(&stdout_bytes);
    let trimmed_stdout = stdout_str.trim();

    let (data, text, mut truncated) = if !stdout_truncated && !trimmed_stdout.is_empty() {
        match serde_json::from_str::<serde_json::Value>(trimmed_stdout) {
            Ok(parsed) => (Some(parsed), None, false),
            Err(_) => {
                let (bounded, was_trunc) = truncate_utf8(trimmed_stdout, MAX_TEXT_BYTES);
                (None, Some(bounded), was_trunc)
            }
        }
    } else if trimmed_stdout.is_empty() {
        (None, None, stdout_truncated)
    } else {
        let (bounded, _) = truncate_utf8(trimmed_stdout, MAX_TEXT_BYTES);
        (None, Some(bounded), true)
    };

    if stdout_truncated {
        truncated = true;
    }

    let state_changed = if !request.operation.is_mutation() {
        Some(false)
    } else if ok {
        Some(true)
    } else {
        None
    };

    serialize_command_result(
        started,
        &EvolveKnowledgeResponse {
            ok,
            action: action.to_string(),
            exit_code,
            data,
            text,
            stderr: stderr_clean,
            error_kind: if ok {
                None
            } else {
                Some("evolve_command_failed".to_string())
            },
            truncated,
            state_changed,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use webcodex_core::evolve_knowledge::{
        EvolveKnowledgeManageOperation, EvolveKnowledgeOperation, EvolveKnowledgeReadOperation,
        EvolveKnowledgeScope, EvolveWikiKind,
    };

    fn write_project_registration(registry_dir: &Path, id: &str, root: &Path, allow_patch: bool) {
        fs::create_dir_all(registry_dir).unwrap();
        let escaped = root.to_string_lossy().replace('\\', "\\\\");
        let toml = format!(
            "id = \"{id}\"\nname = \"Test\"\npath = \"{escaped}\"\nallow_patch = {allow_patch}\n"
        );
        fs::write(registry_dir.join(format!("{id}.toml")), toml).unwrap();
    }

    fn decode_response(res: CommandResult) -> EvolveKnowledgeResponse {
        assert_eq!(res.exit_code, Some(0));
        serde_json::from_str(res.stdout.as_deref().unwrap()).unwrap()
    }

    #[test]
    fn rejects_mutations_on_read_only_project_and_unapproved_apply() {
        let tmp = tempfile::tempdir().unwrap();
        let project_root = tmp.path().join("repo");
        let registry_dir = tmp.path().join("registry");
        fs::create_dir_all(&project_root).unwrap();
        write_project_registration(&registry_dir, "demo", &project_root, false);

        let policy = RunnerPolicy {
            allow_raw_shell: true,
            allow_cwd_anywhere: true,
            allowed_roots: vec![],
            max_timeout_secs: 60,
            max_output_bytes: 256 * 1024,
            managed_worktree_root: None,
        };

        let mutating = EvolveKnowledgeRequest {
            project_id: "demo".into(),
            operation: EvolveKnowledgeOperation::Manage(
                EvolveKnowledgeManageOperation::AddEpisodic {
                    text: "Should be blocked on read-only project".into(),
                    record_type: None,
                    scene: None,
                    session: None,
                    topic: None,
                    tags: vec![],
                    evidence: vec![],
                    supersedes: vec![],
                    scope: Some(EvolveKnowledgeScope::Project),
                },
            ),
            timeout_secs: Some(15),
        };
        let resp = decode_response(handle_evolve_knowledge_request(
            &policy,
            &registry_dir,
            &mutating,
        ));
        assert!(!resp.ok);
        assert_eq!(resp.error_kind.as_deref(), Some("project_read_only"));
        assert_eq!(resp.state_changed, Some(false));

        write_project_registration(&registry_dir, "demo", &project_root, true);
        let unapproved = EvolveKnowledgeRequest {
            project_id: "demo".into(),
            operation: EvolveKnowledgeOperation::Manage(
                EvolveKnowledgeManageOperation::ApplyChange {
                    change_id: "chg_deadbeef".into(),
                    confirm_human_approval: false,
                    scope: None,
                },
            ),
            timeout_secs: Some(15),
        };
        let resp = decode_response(handle_evolve_knowledge_request(
            &policy,
            &registry_dir,
            &unapproved,
        ));
        assert!(!resp.ok);
        assert_eq!(resp.error_kind.as_deref(), Some("invalid_arguments"));
        assert_eq!(resp.state_changed, Some(false));
    }

    #[test]
    fn real_evolve_cli_roundtrip_init_episodic_search_stage_and_approved_apply() {
        if resolve_evolve_command(None).is_none() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let project_root = tmp.path().join("repo");
        let registry_dir = tmp.path().join("registry");
        fs::create_dir_all(&project_root).unwrap();
        write_project_registration(&registry_dir, "demo", &project_root, true);

        let policy = RunnerPolicy {
            allow_raw_shell: true,
            allow_cwd_anywhere: true,
            allowed_roots: vec![],
            max_timeout_secs: 60,
            max_output_bytes: 256 * 1024,
            managed_worktree_root: None,
        };

        // 1. Safe wiki init
        let init_req = EvolveKnowledgeRequest {
            project_id: "demo".into(),
            operation: EvolveKnowledgeOperation::Manage(EvolveKnowledgeManageOperation::Init),
            timeout_secs: Some(30),
        };
        let init_resp = decode_response(handle_evolve_knowledge_request(
            &policy,
            &registry_dir,
            &init_req,
        ));
        assert!(init_resp.ok, "init failed: {:?}", init_resp);

        // 2. Add episodic memory
        let add_req = EvolveKnowledgeRequest {
            project_id: "demo".into(),
            operation: EvolveKnowledgeOperation::Manage(
                EvolveKnowledgeManageOperation::AddEpisodic {
                    text:
                        "WebCodex runner pins evolve --root to the authoritative project directory"
                            .into(),
                    record_type: Some("decision".into()),
                    scene: Some("design".into()),
                    session: None,
                    topic: Some("webcodex".into()),
                    tags: vec!["evolve".into()],
                    evidence: vec!["test:roundtrip".into()],
                    supersedes: vec![],
                    scope: Some(EvolveKnowledgeScope::Project),
                },
            ),
            timeout_secs: Some(30),
        };
        let add_resp = decode_response(handle_evolve_knowledge_request(
            &policy,
            &registry_dir,
            &add_req,
        ));
        assert!(add_resp.ok, "add_episodic failed: {:?}", add_resp);
        assert_eq!(add_resp.state_changed, Some(true));

        // 3. Knowledge Gate search_context
        let search_req = EvolveKnowledgeRequest {
            project_id: "demo".into(),
            operation: EvolveKnowledgeOperation::Read(
                EvolveKnowledgeReadOperation::SearchContext {
                    query: "authoritative project directory".into(),
                    from: Some(webcodex_core::evolve_knowledge::EvolveSearchFrom::Kb),
                    scope: Some(EvolveKnowledgeScope::Project),
                    task: None,
                    paths: vec![],
                    categories: vec![],
                    session: None,
                    memory_session: None,
                    reads_path: Some(".evolve/test-reads.json".into()),
                    expand_fuzzy: false,
                    limit: Some(10),
                    format: None,
                },
            ),
            timeout_secs: Some(30),
        };
        let search_resp = decode_response(handle_evolve_knowledge_request(
            &policy,
            &registry_dir,
            &search_req,
        ));
        assert!(search_resp.ok, "search_context failed: {:?}", search_resp);
        assert_eq!(search_resp.state_changed, Some(false));
        let data_json = search_resp.data.as_ref().expect("search returns JSON");
        assert!(
            data_json
                .to_string()
                .contains("authoritative project directory"),
            "expected episodic hit in search output: {data_json}"
        );

        // 4. Stage a formal Wiki constraint (must NOT write wiki/entries/ yet)
        let stage_req = EvolveKnowledgeRequest {
            project_id: "demo".into(),
            operation: EvolveKnowledgeOperation::Manage(
                EvolveKnowledgeManageOperation::StageWikiAdd {
                    text: "2026-12-17 webcodex: Always run evolve via governed tools.".into(),
                    kind: EvolveWikiKind::Constraint,
                    title: Some("Governed evolve rule".into()),
                    entry_scopes: vec!["project".into()],
                    categories: vec!["arch".into()],
                    topic: None,
                    tags: vec!["evolve".into()],
                    evidence: vec!["test:roundtrip".into()],
                    promoted_from: vec![],
                    supersedes: vec![],
                    closeout_id: None,
                    candidate_id: None,
                    scope: Some(EvolveKnowledgeScope::Project),
                },
            ),
            timeout_secs: Some(30),
        };
        let stage_resp = decode_response(handle_evolve_knowledge_request(
            &policy,
            &registry_dir,
            &stage_req,
        ));
        assert!(stage_resp.ok, "stage_wiki_add failed: {:?}", stage_resp);
        let stage_data = stage_resp.data.as_ref().expect("stage returns JSON");
        let change_id = stage_data
            .get("change_id")
            .or_else(|| stage_data.get("id"))
            .or_else(|| stage_data.get("change").and_then(|c| c.get("id")))
            .and_then(|v| v.as_str())
            .expect("staged change_id present")
            .to_string();

        // Confirm wiki/entries/ is still empty before approval!
        let entries_dir = project_root.join("wiki").join("entries");
        let entries_before: Vec<_> = fs::read_dir(&entries_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert!(
            entries_before.is_empty(),
            "staging must not write wiki/entries/ before apply_change"
        );

        // 5. Apply staged change with explicit confirm_human_approval=true
        let apply_req = EvolveKnowledgeRequest {
            project_id: "demo".into(),
            operation: EvolveKnowledgeOperation::Manage(
                EvolveKnowledgeManageOperation::ApplyChange {
                    change_id,
                    confirm_human_approval: true,
                    scope: Some(EvolveKnowledgeScope::Project),
                },
            ),
            timeout_secs: Some(30),
        };
        let apply_resp = decode_response(handle_evolve_knowledge_request(
            &policy,
            &registry_dir,
            &apply_req,
        ));
        assert!(apply_resp.ok, "apply_change failed: {:?}", apply_resp);

        let entries_after: Vec<_> = fs::read_dir(&entries_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert!(
            !entries_after.is_empty(),
            "approved apply_change must publish entry into wiki/entries/"
        );
    }
}
