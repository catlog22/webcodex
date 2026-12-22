use super::*;
use crate::model_workflow::ModelWorkflowPolicy;
use webcodex_core::evolve_knowledge::{
    EvolveKnowledgeOperation, EvolveKnowledgeRequest, EVOLVE_KNOWLEDGE_REQUEST_KIND,
};

const CLIENT: &str = "workflow-startup";

async fn fixture(root: &Path, capable: bool) -> (ToolRuntime, String) {
    seed_coding_repository(root, "Project rule");
    let runtime = ToolRuntime::new_for_tests();
    register_agent_with_projects(
        &runtime,
        CLIENT,
        None,
        RunnerCapabilities {
            shell: true,
            git: true,
            file_read: true,
            file_write: true,
            evolve_knowledge_v1: true,
            evolve_workflow_v1: capable,
            ..Default::default()
        },
        vec![registered_project("demo", &root.to_string_lossy())],
    )
    .await;
    (
        runtime,
        crate::tool_runtime::runner_project_runtime_id(CLIENT, "demo"),
    )
}

fn dispatch(runtime: &ToolRuntime, call: ToolCall) -> tokio::task::JoinHandle<ToolResult> {
    let runtime = runtime.clone();
    tokio::spawn(async move {
        runtime
            .dispatch_with_auth(call, Some(&auth_context(None, true)))
            .await
    })
}

#[tokio::test]
async fn evolve_gate_precedes_observations_and_session_actions_use_the_same_target() {
    let root = tempfile::tempdir().unwrap();
    let (runtime, project) = fixture(root.path(), true).await;
    let task = dispatch(
        &runtime,
        work_on_project_call(&project, "repair workflow startup", None),
    );
    let gate = wait_for_patch_agent_request(&runtime, CLIENT).await;
    assert_eq!(gate.kind, EVOLVE_KNOWLEDGE_REQUEST_KIND);
    let typed: EvolveKnowledgeRequest =
        serde_json::from_str(gate.content.as_deref().unwrap()).unwrap();
    assert!(typed.expected_project_identity.is_some());
    assert!(matches!(
        typed.operation,
        EvolveKnowledgeOperation::Startup {
            only_managed: false,
            ..
        }
    ));
    assert!(
        probe_patch_agent_request(&runtime, CLIENT).await.is_none(),
        "Git and file observation raced the gate"
    );
    let response = json!({"ok":true, "action":"search_context","state_changed":false,"exit_code":0,"data":{
        "schema_version":"evolve-context/1.0", "mode":"context", "constraints":[], "references":[],
        "episodic":[{"scope":"project","id":"abcde123","content":"PRIVATE_BODY"},
                    {"scope":"global","id":"hidden"}]
    }});
    complete_patch_agent_request(
        &runtime,
        CLIENT,
        &gate.request_id,
        0,
        &response.to_string(),
        "",
    )
    .await;
    let (result, requests) = record_startup_requests(&runtime, CLIENT, task).await;
    assert!(result.success, "{:?}", result.error);
    assert!(!requests.is_empty());
    assert_eq!(
        result.output["evolve_context"],
        json!({"available":true,"incomplete":true,
         "hits":[{"group":"episodic","id":"abcde123"}]})
    );
    assert!(!result.output.to_string().contains("PRIVATE_BODY"));
    let schema = crate::tool_runtime::registry::output_schema_for_tool("work_on_project");
    crate::tool_runtime::startup_brief::validate_schema_instance_for_test(
        &json!({"success":true, "output":result.output}),
        &schema,
    )
    .unwrap();
    let session_id = result.output["session_id"].as_str().unwrap();
    let call = ToolCall::from_tool_name(
        "manage_evolve_session",
        json!({
            "project":project, "session_id":session_id,
            "operation":{"action":"create","objective":"Verify startup","request_id":"create-1"}
        }),
    )
    .unwrap();
    let task = dispatch(&runtime, call);
    let req = wait_for_patch_agent_request(&runtime, CLIENT).await;
    let mutation: EvolveKnowledgeRequest =
        serde_json::from_str(req.content.as_deref().unwrap()).unwrap();
    assert_eq!(
        mutation.expected_project_identity,
        typed.expected_project_identity
    );
    assert!(
        matches!(&mutation.operation, EvolveKnowledgeOperation::Session {session_id: id, ..} if id == session_id)
    );
    // A malformed result after dispatch never becomes a safe retry.
    complete_patch_agent_request(&runtime, CLIENT, &req.request_id, 0, "{}", "").await;
    let uncertain = task.await.unwrap();
    assert!(!uncertain.success);
    assert_eq!(uncertain.output["error_kind"], "invalid_runner_response");
    assert!(uncertain.output.get("state_changed").is_none());
    assert!(probe_patch_agent_request(&runtime, CLIENT).await.is_none());

    // Explicit recovery also opens a writable SQLite store. A caller
    // limited to project:read must never enqueue that operation.
    let reader = oauth_bridge_auth_context("reader", &[crate::auth::SCOPE_PROJECT_READ]);
    let resolved = runtime
        .resolve_project_input_for_auth(&project, Some(&auth_context(None, true)))
        .await
        .unwrap();
    let denied = runtime
        .execute_evolve(
            &resolved,
            EvolveKnowledgeOperation::session_status(session_id.into()),
            None,
            Some(&reader),
        )
        .await
        .unwrap_err();
    assert_eq!(denied.output["error_kind"], "insufficient_scope");
    assert_eq!(denied.output["state_changed"], false);
    assert!(probe_patch_agent_request(&runtime, CLIENT).await.is_none());

    let finish = ToolCall::from_tool_name(
        "finish_coding_task",
        json!({
            "project":project, "session_id":session_id, "summary_only":true,
            "include_handoff":false,"include_hygiene":false
        }),
    )
    .unwrap();
    let task = dispatch(&runtime, finish);
    let req = wait_for_patch_agent_request(&runtime, CLIENT).await;
    let status: EvolveKnowledgeRequest =
        serde_json::from_str(req.content.as_deref().unwrap()).unwrap();
    assert_eq!(
        status.operation,
        EvolveKnowledgeOperation::session_status(session_id.into())
    );
    let open = json!({"id":session_id, "status":"open", "orchestration_revision":4});
    let response = json!({"ok":true, "action":"session_status", "exit_code":0, "state_changed":false, "data":open});
    complete_patch_agent_request(
        &runtime,
        CLIENT,
        &req.request_id,
        0,
        &response.to_string(),
        "",
    )
    .await;
    let (finished, remaining) = record_startup_requests(&runtime, CLIENT, task).await;
    assert!(finished.success, "{:?}", finished.error);
    assert_eq!(
        finished.output["evolve_follow_up"],
        json!({"session_id":session_id,"status":"open","orchestration_revision":4})
    );
    assert!(!remaining
        .iter()
        .any(|kind| kind == EVOLVE_KNOWLEDGE_REQUEST_KIND));
}

#[tokio::test]
async fn evolve_gate_skips_builtin_and_does_not_dispatch_on_legacy_runner() {
    for (capable, policy) in [(true, "builtin"), (false, "self_evolve")] {
        let root = tempfile::tempdir().unwrap();
        let (runtime, project) = fixture(root.path(), capable).await;
        let runtime = runtime.with_model_workflow_policy(
            ModelWorkflowPolicy::from_settings(Some(policy), None, None).unwrap(),
        );
        let task = dispatch(
            &runtime,
            work_on_project_call(&project, "read a file", None),
        );
        let (result, requests) = record_startup_requests(&runtime, CLIENT, task).await;
        assert!(result.success, "{:?}", result.error);
        assert!(!requests
            .iter()
            .any(|kind| kind == EVOLVE_KNOWLEDGE_REQUEST_KIND));
        if capable {
            assert!(result.output.get("evolve_context").is_none());
        } else {
            assert_eq!(result.output["evolve_context"]["available"], false);
        }
    }
}
