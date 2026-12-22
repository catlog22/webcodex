//! Server-side dispatch for Evolve knowledge and workflow operations.
//!
//! Runner-backed Projects dispatch over the typed `EvolveKnowledge` Runner RPC;
//! local Projects execute the same governed `evolve` CLI invocation directly
//! against their authoritative Project root.

use super::{ToolResult, ToolRuntime};
use crate::auth::{AuthContext, SCOPE_PROJECT_WRITE};
use crate::runner_http::{requested_by_from_auth, runner_access_from_auth, RunnerFeature};
use serde_json::{json, Value};
use std::time::Duration;
use webcodex_core::evolve_knowledge::{
    EvolveKnowledgeOperation, EvolveKnowledgeReadOperation, EvolveKnowledgeRequest,
    EvolveKnowledgeResponse, EvolveRunOperation, EvolveSessionOperation, EvolveStepChange,
    EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES,
};
use webcodex_core::runner_protocol::ShellRunResponse;
use webcodex_workspace::evolve_knowledge::execute as execute_local_evolve;

const RUNNER_WAIT_GRACE_SECS: u64 = 5;

fn failure(
    action: &str,
    error_kind: &str,
    message: &str,
    effect_uncertain: bool,
) -> EvolveKnowledgeResponse {
    EvolveKnowledgeResponse {
        ok: false,
        action: action.to_string(),
        exit_code: None,
        data: None,
        text: None,
        stderr: Some(message.to_string()),
        error_kind: Some(error_kind.to_string()),
        truncated: false,
        state_changed: (!effect_uncertain).then_some(false),
    }
}

fn pre_execution_error(action: &str, error_kind: &str, message: &str) -> ToolResult {
    response_to_tool_result(failure(action, error_kind, message, false))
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

// The CLI stores the original receipt on a replay. Match that request's
// identity and resulting revisions, never a later Session or Run snapshot.
fn workflow_data_matches(operation: &EvolveKnowledgeOperation, data: &Value) -> bool {
    use EvolveKnowledgeOperation::{Read, Run, Session, Startup};
    use EvolveKnowledgeReadOperation::{RunStatus, SessionStatus};
    let receipt = |request: &str, action: &str, revision: u64| {
        data["receipt"]["request_id"] == request
            && data["receipt"]["actor"] == "webcodex"
            && data["receipt"]["action"] == action
            && data["orchestration_revision"] == revision
    };
    match operation {
        Startup { .. } => {
            data["schema_version"] == "evolve-context/1.0" && data["mode"] == "context"
        }
        Read(SessionStatus { session_id, .. }) => {
            let valid = |entry: &Value| {
                entry["id"].as_str().is_some_and(|id| !id.is_empty())
                    && matches!(entry["status"].as_str(), Some("open" | "completed"))
                    && entry["orchestration_revision"].is_u64()
            };
            match session_id {
                Some(id) => data["id"] == id.trim() && valid(data),
                None => data.as_array().is_some_and(|list| list.iter().all(valid)),
            }
        }
        Read(RunStatus {
            session_id,
            run_id,
            check,
        }) => {
            data["session_id"] == session_id.trim()
                && data["run_id"] == run_id.trim()
                && data["revision"].is_u64()
                && data["orchestration_revision"].is_u64()
                && matches!(
                    data["status"].as_str(),
                    Some("running" | "blocked" | "failed" | "cancelled" | "sealed")
                )
                && (!check || data["completion_preflight"]["ready"].is_boolean())
        }
        Session {
            session_id,
            operation,
        } => {
            if data["session_id"] != session_id.as_str() {
                return false;
            }
            match operation {
                EvolveSessionOperation::Create { request_id, .. } => {
                    receipt(request_id, "session.open", 0) && data["status"] == "open"
                }
                EvolveSessionOperation::Step {
                    request_id,
                    expected_orchestration_revision,
                    step_id,
                    change,
                } => {
                    let (action, status) = match change {
                        EvolveStepChange::Add { .. } => ("chain.insert", "pending"),
                        EvolveStepChange::Update { .. } => ("chain.replace", "pending"),
                        EvolveStepChange::Delete { .. } => ("chain.skip", "skipped"),
                    };
                    receipt(request_id, action, expected_orchestration_revision + 1)
                        && data["step_id"] == step_id.as_str()
                        && data["status"] == status
                }
                EvolveSessionOperation::Amend {
                    request_id,
                    expected_orchestration_revision,
                    objective,
                    ..
                } => {
                    receipt(
                        request_id,
                        "session.amend",
                        expected_orchestration_revision + 1,
                    ) && data["objective"] == objective.trim()
                        && data["amendment_id"]
                            .as_str()
                            .is_some_and(|id| !id.is_empty())
                }
                EvolveSessionOperation::Complete {
                    request_id,
                    expected_orchestration_revision,
                } => {
                    receipt(
                        request_id,
                        "session.complete",
                        expected_orchestration_revision + 1,
                    ) && data["status"] == "completed"
                        && data["completion_id"]
                            .as_str()
                            .is_some_and(|id| !id.is_empty())
                }
            }
        }
        Run {
            session_id,
            operation,
        } => {
            if data["session_id"] != session_id.as_str() {
                return false;
            }
            match operation {
                EvolveRunOperation::Create {
                    request_id,
                    expected_orchestration_revision,
                    ..
                } => {
                    receipt(request_id, "run.next", expected_orchestration_revision + 1)
                        && data["run_id"]
                            .as_str()
                            .and_then(|id| id.strip_prefix("run-"))
                            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                        && data["status"] == "running"
                        && data["revision"] == 0
                }
                EvolveRunOperation::Complete {
                    request_id,
                    expected_orchestration_revision,
                    run_id,
                    expected_run_revision,
                    ..
                } => {
                    receipt(
                        request_id,
                        "run.complete",
                        expected_orchestration_revision + 1,
                    ) && data["run_id"] == run_id.as_str()
                        && data["revision"] == expected_run_revision + 1
                        && data["status"] == "sealed"
                }
                EvolveRunOperation::Transition {
                    request_id,
                    expected_orchestration_revision,
                    run_id,
                    expected_run_revision,
                    status,
                    ..
                } => {
                    receipt(
                        request_id,
                        "run.transition",
                        expected_orchestration_revision + 1,
                    ) && data["run_id"] == run_id.as_str()
                        && data["revision"] == expected_run_revision + 1
                        && data["status"] == json!(status)
                }
                EvolveRunOperation::Decide {
                    request_id,
                    expected_orchestration_revision,
                    decision_id,
                    verdict,
                    ..
                } => {
                    receipt(
                        request_id,
                        "run.decide",
                        expected_orchestration_revision + 1,
                    ) && data["decision_ref"] == decision_id.as_str()
                        && data["verdict"] == json!(verdict)
                }
            }
        }
        _ => false,
    }
}

fn checked_response(
    operation: &EvolveKnowledgeOperation,
    response: Option<EvolveKnowledgeResponse>,
    invalid_kind: &str,
) -> EvolveKnowledgeResponse {
    let mutation = operation.is_mutation();
    response
        .filter(|reply| {
            if reply.action != operation.action_name() {
                return false;
            }
            if !operation.is_workflow() {
                return true;
            }
            if reply.truncated || reply.text.is_some() {
                return false;
            }
            if reply.ok {
                reply.exit_code == Some(0)
                    && reply.state_changed == Some(mutation)
                    && reply.error_kind.is_none()
                    && reply.stderr.is_none()
                    && reply
                        .data
                        .as_ref()
                        .is_some_and(|data| workflow_data_matches(operation, data))
            } else {
                reply.exit_code != Some(0)
                    && reply.data.is_none()
                    && reply
                        .error_kind
                        .as_deref()
                        .is_some_and(|kind| !kind.is_empty())
                    && reply
                        .stderr
                        .as_deref()
                        .is_some_and(|message| !message.is_empty())
                    && match reply.state_changed {
                        Some(false) => !mutation || reply.exit_code.is_none(),
                        None => mutation,
                        Some(true) => false,
                    }
            }
        })
        .unwrap_or_else(|| {
            failure(
                operation.action_name(),
                invalid_kind,
                "Invalid or incomplete Evolve response.",
                mutation,
            )
        })
}

fn runner_response(
    operation: &EvolveKnowledgeOperation,
    wire: ShellRunResponse,
) -> EvolveKnowledgeResponse {
    if let Some(error) = wire.error {
        let uncertain = wire.request_dispatched != Some(false) && operation.is_mutation();
        let mut response = failure(
            operation.action_name(),
            "runner_execution_failed",
            &error,
            uncertain,
        );
        response.exit_code = wire.exit_code;
        return response;
    }
    let response = wire
        .stdout
        .as_deref()
        .filter(|stdout| {
            !operation.is_workflow()
                || (wire.success
                    && wire.exit_code == Some(0)
                    && wire.request_dispatched == Some(true)
                    && !wire.stdout_truncated
                    && !wire.stderr_truncated
                    && wire.stderr.as_deref().is_none_or(str::is_empty)
                    && stdout.len() <= EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES)
        })
        .and_then(|stdout| serde_json::from_str(stdout).ok());
    checked_response(operation, response, "invalid_runner_response")
}

impl ToolRuntime {
    pub(super) async fn dispatch_evolve_authorized(
        &self,
        project_resolution: Option<
            Result<super::project_resolution::ResolvedProject, super::ProjectResolverError>,
        >,
        operation: EvolveKnowledgeOperation,
        timeout_secs: Option<u64>,
        auth: Option<&AuthContext>,
    ) -> ToolResult {
        let project = match project_resolution {
            Some(Ok(project)) => project,
            Some(Err(error)) => return error.into_tool_result(),
            None => return ToolResult::err("A resolved Project is required for Self Evolve"),
        };
        // Governance has already authorized the business Session. Projectless
        // Sessions cannot act as a controller for any Project's workflow.
        if let EvolveKnowledgeOperation::Session { session_id, .. }
        | EvolveKnowledgeOperation::Run { session_id, .. } = &operation
        {
            if self
                .sessions
                .session_project(session_id)
                .flatten()
                .as_deref()
                != Some(project.resolved_id.as_str())
                || self.sessions.lifecycle_state(session_id)
                    != Some(super::sessions::SessionLifecycle::Active)
            {
                return pre_execution_error(
                    operation.action_name(),
                    "evolve_session_unbound",
                    "Self Evolve requires the exact active Project-bound Workflow Session.",
                );
            }
        }
        match self
            .execute_evolve(&project, operation, timeout_secs, auth)
            .await
        {
            Ok(response) => response_to_tool_result(response),
            Err(result) => result,
        }
    }

    pub(super) async fn execute_evolve(
        &self,
        resolved: &super::project_resolution::ResolvedProject,
        operation: EvolveKnowledgeOperation,
        timeout_secs: Option<u64>,
        auth: Option<&AuthContext>,
    ) -> Result<EvolveKnowledgeResponse, ToolResult> {
        let action = operation.action_name();
        if let Err(reason) = operation.validate() {
            return Err(pre_execution_error(action, "invalid_arguments", reason));
        }
        if operation.requires_project_write() {
            if !resolved.config.allow_patch {
                return Err(pre_execution_error(
                    action,
                    "project_read_only",
                    "Target Project does not allow writes (allow_patch=false).",
                ));
            }
            if auth.is_some_and(|auth| !auth.has_scope(SCOPE_PROJECT_WRITE)) {
                return Err(pre_execution_error(
                    action,
                    "insufficient_scope",
                    "This Evolve operation requires project:write.",
                ));
            }
        }

        if let Some((_, runner_project_id)) = resolved
            .resolved_id
            .strip_prefix("agent:")
            .and_then(|v| v.split_once(':'))
        {
            let client_id = resolved.config.client_id.clone();
            let request = EvolveKnowledgeRequest {
                project_id: runner_project_id.to_string(),
                expected_project_identity: if operation.is_workflow() {
                    Some(resolved.require_live_workflow_project_identity()?)
                } else {
                    None
                },
                operation: operation.clone(),
                timeout_secs,
            };
            if let Err(reason) = request.validate() {
                return Err(pre_execution_error(action, "invalid_arguments", reason));
            }
            let wait_secs = request.effective_timeout_secs() + RUNNER_WAIT_GRACE_SECS;
            let access = runner_access_from_auth(auth);
            let semantic = match self
                .runner_registry
                .get_runner_semantic_view_checked_for_auth(&client_id, access.as_ref())
                .await
            {
                Ok(semantic) => semantic,
                Err(error) => {
                    return Err(pre_execution_error(action, "runner_unavailable", &error));
                }
            };
            if request.operation.is_workflow() {
                if !semantic.supports(RunnerFeature::EvolveWorkflow) {
                    return Err(pre_execution_error(
                        action,
                        "capability_unavailable",
                        "Runner has no trusted Self Evolve workflow runtime.",
                    ));
                }
                if semantic.view.runner_instance_id != resolved.runner_instance_id {
                    return Err(pre_execution_error(
                        action,
                        "runner_replaced",
                        "Self Evolve target changed before dispatch.",
                    ));
                }
            }
            if !semantic.supports(RunnerFeature::EvolveKnowledge) {
                return Err(pre_execution_error(
                    action,
                    "capability_unavailable",
                    "Runner does not support evolve_knowledge_v1; update the Runner and retry.",
                ));
            }
            let runner_instance_id = semantic.view.runner_instance_id.clone();
            if runner_instance_id.is_empty() {
                return Err(pre_execution_error(
                    action,
                    "runner_unavailable",
                    "Exact Runner instance is unavailable.",
                ));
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
                    return Err(pre_execution_error(action, kind, &error));
                }
            };

            let wire_response =
                match tokio::time::timeout(Duration::from_secs(wait_secs), receiver).await {
                    Ok(Ok(response)) => response,
                    Ok(Err(_)) | Err(_) => {
                        self.runner_registry
                            .cancel_request_dispatch_state(&request_id)
                            .await;
                        return Ok(failure(
                            action,
                            "evolve_timeout",
                            "Timed out waiting for Runner Evolve response.",
                            operation.is_mutation(),
                        ));
                    }
                };

            Ok(runner_response(&operation, wire_response))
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
                let response = execute_local_evolve(&root_path, &operation, timeout);
                checked_response(&operation, Some(response), "invalid_evolve_response")
            })
            .await
            {
                Ok(response) => Ok(response),
                Err(_) => Ok(failure(
                    action,
                    "evolve_worker_failed",
                    "Local Evolve knowledge worker task failed.",
                    is_mutation,
                )),
            }
        }
    }
}

#[cfg(test)]
mod tests;
