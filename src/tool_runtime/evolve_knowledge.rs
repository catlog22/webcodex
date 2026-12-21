//! Server-side dispatch for `evolve_knowledge_read` and `evolve_knowledge_manage`.
//!
//! Runner-backed Projects dispatch over the typed `EvolveKnowledge` Runner RPC;
//! local Projects execute the same governed `evolve` CLI invocation directly
//! against their authoritative Project root.

use super::{ToolResult, ToolRuntime};
use crate::auth::AuthContext;
use crate::runner_http::{requested_by_from_auth, runner_access_from_auth, RunnerFeature};
use serde_json::json;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use webcodex_core::evolve_knowledge::{
    is_self_hosting_evolve_checkout, normalize_external_cli_path, EvolveKnowledgeManageOperation,
    EvolveKnowledgeOperation, EvolveKnowledgeReadOperation, EvolveKnowledgeRequest,
    EvolveKnowledgeResponse, EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES,
};

const MAX_STDERR_BYTES: usize = 8 * 1024;
const MAX_TEXT_BYTES: usize = 192 * 1024;
const RUNNER_WAIT_GRACE_SECS: u64 = 5;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn pre_execution_error(action: &str, error_kind: &str, message: &str) -> ToolResult {
    let response = EvolveKnowledgeResponse {
        ok: false,
        action: action.to_string(),
        exit_code: None,
        data: None,
        text: None,
        stderr: Some(message.to_string()),
        error_kind: Some(error_kind.to_string()),
        truncated: false,
        state_changed: Some(false),
    };
    ToolResult::err_with_output(
        message.to_string(),
        serde_json::to_value(response).unwrap_or_else(
            |_| json!({"ok": false, "error_kind": error_kind, "state_changed": false}),
        ),
    )
}

fn response_to_tool_result(response: EvolveKnowledgeResponse) -> ToolResult {
    let ok = response.ok;
    let error_msg = response
        .stderr
        .clone()
        .or_else(|| {
            response
                .error_kind
                .as_deref()
                .map(|kind| format!("evolve knowledge {} failed ({kind})", response.action))
        })
        .unwrap_or_else(|| format!("evolve knowledge {} failed", response.action));
    let output = serde_json::to_value(&response).unwrap_or_else(
        |_| json!({"ok": ok, "action": response.action, "error_kind": response.error_kind}),
    );
    if ok {
        ToolResult::ok(output)
    } else {
        ToolResult::err_with_output(error_msg, output)
    }
}

impl ToolRuntime {
    pub(super) async fn evolve_knowledge_read(
        &self,
        project: String,
        operation: EvolveKnowledgeReadOperation,
        timeout_secs: Option<u64>,
        auth: Option<&AuthContext>,
    ) -> ToolResult {
        self.evolve_knowledge_dispatch(
            project,
            EvolveKnowledgeOperation::Read(operation),
            timeout_secs,
            auth,
        )
        .await
    }

    pub(super) async fn evolve_knowledge_manage(
        &self,
        project: String,
        operation: EvolveKnowledgeManageOperation,
        timeout_secs: Option<u64>,
        auth: Option<&AuthContext>,
    ) -> ToolResult {
        self.evolve_knowledge_dispatch(
            project,
            EvolveKnowledgeOperation::Manage(operation),
            timeout_secs,
            auth,
        )
        .await
    }

    async fn evolve_knowledge_dispatch(
        &self,
        project: String,
        operation: EvolveKnowledgeOperation,
        timeout_secs: Option<u64>,
        auth: Option<&AuthContext>,
    ) -> ToolResult {
        let action = operation.action_name();
        if let Err(reason) = operation.validate() {
            return pre_execution_error(action, "invalid_arguments", reason);
        }

        let resolved = match self.resolve_project_input_for_auth(&project, auth).await {
            Ok(resolved) => resolved,
            Err(cause) => return cause.into_tool_result(),
        };

        if operation.is_mutation() && !resolved.config.allow_patch {
            return pre_execution_error(
                action,
                "project_read_only",
                "Target Project does not allow mutations (allow_patch=false).",
            );
        }

        if let Some((_, runner_project_id)) = resolved
            .resolved_id
            .strip_prefix("agent:")
            .and_then(|v| v.split_once(':'))
        {
            let client_id = resolved.config.client_id.clone();
            let request = EvolveKnowledgeRequest {
                project_id: runner_project_id.to_string(),
                operation,
                timeout_secs,
            };
            if let Err(reason) = request.validate() {
                return pre_execution_error(action, "invalid_arguments", reason);
            }
            let wait_secs = request.effective_timeout_secs() + RUNNER_WAIT_GRACE_SECS;
            let is_mutation = request.operation.is_mutation();
            let access = runner_access_from_auth(auth);
            let semantic = match self
                .runner_registry
                .get_runner_semantic_view_checked_for_auth(&client_id, access.as_ref())
                .await
            {
                Ok(semantic) => semantic,
                Err(error) => {
                    return pre_execution_error(action, "runner_unavailable", &error);
                }
            };
            if !semantic.supports(RunnerFeature::EvolveKnowledge) {
                return pre_execution_error(
                    action,
                    "capability_unavailable",
                    "Runner does not support evolve_knowledge_v1; update the Runner and retry.",
                );
            }
            let runner_instance_id = semantic.view.runner_instance_id.clone();
            if runner_instance_id.is_empty() {
                return pre_execution_error(
                    action,
                    "runner_unavailable",
                    "Exact Runner instance is unavailable.",
                );
            }
            let (request_id, receiver) = match self
                .runner_registry
                .enqueue_evolve_knowledge(
                    &client_id,
                    &runner_instance_id,
                    request,
                    access.as_ref(),
                    requested_by_from_auth(auth),
                )
                .await
            {
                Ok(pair) => pair,
                Err(error) => {
                    let kind = if error.starts_with("capability_unavailable") {
                        "capability_unavailable"
                    } else if error.starts_with("runner_replaced") {
                        "runner_replaced"
                    } else {
                        "runner_dispatch_failed"
                    };
                    return pre_execution_error(action, kind, &error);
                }
            };

            let wire_response = match tokio::time::timeout(Duration::from_secs(wait_secs), receiver)
                .await
            {
                Ok(Ok(response)) => response,
                Ok(Err(_)) | Err(_) => {
                    self.runner_registry
                        .cancel_request_dispatch_state(&request_id)
                        .await;
                    let response = EvolveKnowledgeResponse {
                        ok: false,
                        action: action.to_string(),
                        exit_code: None,
                        data: None,
                        text: None,
                        stderr: Some(
                            "Timed out waiting for Runner evolve knowledge response.".to_string(),
                        ),
                        error_kind: Some("evolve_timeout".to_string()),
                        truncated: false,
                        state_changed: if is_mutation { None } else { Some(false) },
                    };
                    return response_to_tool_result(response);
                }
            };

            if let Some(err) = wire_response.error.as_deref() {
                let not_started = wire_response.request_dispatched == Some(false);
                let response = EvolveKnowledgeResponse {
                    ok: false,
                    action: action.to_string(),
                    exit_code: wire_response.exit_code,
                    data: None,
                    text: None,
                    stderr: Some(err.to_string()),
                    error_kind: Some("runner_execution_failed".to_string()),
                    truncated: false,
                    state_changed: if not_started || !is_mutation {
                        Some(false)
                    } else {
                        None
                    },
                };
                return response_to_tool_result(response);
            }

            let Some(stdout) = wire_response.stdout.as_deref() else {
                return response_to_tool_result(EvolveKnowledgeResponse {
                    ok: false,
                    action: action.to_string(),
                    exit_code: wire_response.exit_code,
                    data: None,
                    text: None,
                    stderr: Some("Runner returned empty evolve knowledge payload.".to_string()),
                    error_kind: Some("invalid_runner_response".to_string()),
                    truncated: false,
                    state_changed: if !is_mutation { Some(false) } else { None },
                });
            };

            match serde_json::from_str::<EvolveKnowledgeResponse>(stdout) {
                Ok(parsed) => response_to_tool_result(parsed),
                Err(_) => response_to_tool_result(EvolveKnowledgeResponse {
                    ok: false,
                    action: action.to_string(),
                    exit_code: wire_response.exit_code,
                    data: None,
                    text: None,
                    stderr: Some("Runner returned malformed evolve knowledge JSON.".to_string()),
                    error_kind: Some("invalid_runner_response".to_string()),
                    truncated: false,
                    state_changed: if !is_mutation { Some(false) } else { None },
                }),
            }
        } else {
            let root_path = resolved.config.root();
            let timeout = timeout_secs
                .unwrap_or(webcodex_core::evolve_knowledge::EVOLVE_KNOWLEDGE_DEFAULT_TIMEOUT_SECS)
                .clamp(
                    1,
                    webcodex_core::evolve_knowledge::EVOLVE_KNOWLEDGE_MAX_TIMEOUT_SECS,
                );
            let is_mutation = operation.is_mutation();
            match tokio::task::spawn_blocking(move || {
                execute_local_evolve(&root_path, &operation, timeout)
            })
            .await
            {
                Ok(response) => response_to_tool_result(response),
                Err(_) => response_to_tool_result(EvolveKnowledgeResponse {
                    ok: false,
                    action: action.to_string(),
                    exit_code: None,
                    data: None,
                    text: None,
                    stderr: Some("Local evolve knowledge worker task failed.".to_string()),
                    error_kind: Some("evolve_worker_failed".to_string()),
                    truncated: false,
                    state_changed: if is_mutation { None } else { Some(false) },
                }),
            }
        }
    }
}

struct LocalEvolveCmd {
    program: PathBuf,
    prefix_args: Vec<String>,
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        #[cfg(windows)]
        {
            let exe = dir.join(format!("{name}.exe"));
            if exe.is_file() {
                return Some(exe);
            }
        }
        let plain = dir.join(name);
        if plain.is_file() {
            return Some(plain);
        }
    }
    None
}

fn resolve_local_node() -> Option<PathBuf> {
    if let Some(found) = find_in_path("node") {
        return Some(found);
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

fn resolve_local_evolve_command(project_root: Option<&Path>) -> Option<LocalEvolveCmd> {
    if let Ok(entry) = std::env::var("EVOLVE_CLI_ENTRY") {
        let entry_path = PathBuf::from(entry.trim());
        if entry_path.is_file() {
            if let Some(node) = resolve_local_node() {
                return Some(LocalEvolveCmd {
                    program: node,
                    prefix_args: vec![normalize_external_cli_path(&entry_path)],
                });
            }
        }
    }
    if let Some(local_cli) = project_root.and_then(is_self_hosting_evolve_checkout) {
        if let Some(node) = resolve_local_node() {
            return Some(LocalEvolveCmd {
                program: node,
                prefix_args: vec![normalize_external_cli_path(&local_cli)],
            });
        }
    }
    #[cfg(windows)]
    {
        if let Some(node) = resolve_local_node() {
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    let exe = dir.join("evolve.exe");
                    if exe.is_file() {
                        return Some(LocalEvolveCmd {
                            program: exe,
                            prefix_args: Vec::new(),
                        });
                    }
                    if dir.join("evolve.cmd").is_file() || dir.join("evolve.ps1").is_file() {
                        let js = dir
                            .join("node_modules")
                            .join("self-evolving-workflow")
                            .join("dist")
                            .join("workflow-cli.js");
                        if js.is_file() {
                            return Some(LocalEvolveCmd {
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
                    return Some(LocalEvolveCmd {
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
        find_in_path("evolve").map(|program| LocalEvolveCmd {
            program,
            prefix_args: Vec::new(),
        })
    }
}

fn drain_pipe<R: Read + Send + 'static>(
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
                        let take = n.min(limit - out.len());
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

fn execute_local_evolve(
    project_root: &Path,
    operation: &EvolveKnowledgeOperation,
    timeout_secs: u64,
) -> EvolveKnowledgeResponse {
    let action = operation.action_name().to_string();
    if !project_root.is_dir() {
        return EvolveKnowledgeResponse {
            ok: false,
            action,
            exit_code: None,
            data: None,
            text: None,
            stderr: Some("Project root directory does not exist.".to_string()),
            error_kind: Some("invalid_project_path".to_string()),
            truncated: false,
            state_changed: Some(false),
        };
    }
    let Some(resolved_cmd) = resolve_local_evolve_command(Some(project_root)) else {
        return EvolveKnowledgeResponse {
            ok: false,
            action,
            exit_code: None,
            data: None,
            text: None,
            stderr: Some(
                "The `evolve` CLI (self-evolving-workflow) is not installed or not resolvable."
                    .to_string(),
            ),
            error_kind: Some("evolve_unavailable".to_string()),
            truncated: false,
            state_changed: Some(false),
        };
    };

    let root_str = normalize_external_cli_path(project_root);
    let cli_args = operation.build_cli_args(&root_str);
    let mut cmd = Command::new(&resolved_cmd.program);
    cmd.args(&resolved_cmd.prefix_args)
        .args(&cli_args)
        .current_dir(project_root)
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
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(error) => {
            return EvolveKnowledgeResponse {
                ok: false,
                action,
                exit_code: None,
                data: None,
                text: None,
                stderr: Some(format!("Failed to start evolve CLI: {error}")),
                error_kind: Some("evolve_spawn_failed".to_string()),
                truncated: false,
                state_changed: Some(false),
            };
        }
    };

    let stdout_handle = child
        .stdout
        .take()
        .map(|p| drain_pipe(p, EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES));
    let stderr_handle = child
        .stderr
        .take()
        .map(|p| drain_pipe(p, MAX_STDERR_BYTES * 2));

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let mut timed_out = false;
    let status = loop {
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
        return EvolveKnowledgeResponse {
            ok: false,
            action,
            exit_code: None,
            data: None,
            text: None,
            stderr: Some(stderr_clean.unwrap_or_else(|| "evolve command timed out".to_string())),
            error_kind: Some("evolve_timeout".to_string()),
            truncated: stdout_truncated,
            state_changed: if operation.is_mutation() {
                None
            } else {
                Some(false)
            },
        };
    }

    let exit_code = status.and_then(|s| s.code());
    let ok = exit_code == Some(0);
    let stdout_str = String::from_utf8_lossy(&stdout_bytes);
    let trimmed = stdout_str.trim();
    let (data, text, truncated) = if !stdout_truncated && !trimmed.is_empty() {
        match serde_json::from_str::<serde_json::Value>(trimmed) {
            Ok(parsed) => (Some(parsed), None, false),
            Err(_) => {
                let mut end = trimmed.len().min(MAX_TEXT_BYTES);
                while !trimmed.is_char_boundary(end) && end > 0 {
                    end -= 1;
                }
                (
                    None,
                    Some(trimmed[..end].to_string()),
                    trimmed.len() > MAX_TEXT_BYTES,
                )
            }
        }
    } else if trimmed.is_empty() {
        (None, None, stdout_truncated)
    } else {
        let mut end = trimmed.len().min(MAX_TEXT_BYTES);
        while !trimmed.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        (None, Some(trimmed[..end].to_string()), true)
    };

    EvolveKnowledgeResponse {
        ok,
        action,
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
        state_changed: if !operation.is_mutation() {
            Some(false)
        } else if ok {
            Some(true)
        } else {
            None
        },
    }
}
