use crate::model_workflow::{
    DefaultWorkflow, GoalWorkflowPreference, McpAppResumeMode, ModelWorkflowPolicy,
    EVOLVE_WORKFLOW_CONTEXT_KEY, GOAL_WORKFLOW_CONTEXT_KEY,
};
use crate::tool_runtime::startup_brief::{
    builtin_coding_workflow_projection_with_policy, validate_schema_instance_for_test,
};
use crate::tool_runtime::tool_inputs::CodingGuidanceProfile;
use crate::tool_runtime::{ToolResult, ToolRuntime};
use serde_json::{json, Value};

#[test]
fn model_workflow_policy_defaults_conservatively_and_rejects_invalid_declarations() {
    assert_eq!(
        ModelWorkflowPolicy::from_values(None, None).unwrap(),
        ModelWorkflowPolicy::default()
    );
    assert_eq!(
        ModelWorkflowPolicy::default().workflow,
        DefaultWorkflow::SelfEvolve
    );
    for invalid in ["", "off", "self-evolve", "unexpected-private-value"] {
        let error = ModelWorkflowPolicy::from_settings(Some(invalid), None, None).unwrap_err();
        assert_eq!(
            error,
            "WEBCODEX_DEFAULT_WORKFLOW must be self_evolve, auto or builtin"
        );
    }
    assert_eq!(
        ModelWorkflowPolicy::default().goal,
        GoalWorkflowPreference::OnDemand
    );
    assert_eq!(
        ModelWorkflowPolicy::default().mcp_app_resume,
        McpAppResumeMode::Unknown
    );
    for goal in ["on_demand", "preferred"] {
        for mode in ["unknown", "user_confirmed", "unattended"] {
            let policy = ModelWorkflowPolicy::from_values(Some(goal), Some(mode)).unwrap();
            assert_eq!(
                policy.mcp_app_resume.allows_unattended_claim(),
                mode == "unattended"
            );
        }
    }
    for invalid in [
        "",
        "true",
        "auto",
        "host_code_mode",
        "unexpected-private-value",
    ] {
        let goal = ModelWorkflowPolicy::from_values(Some(invalid), None).unwrap_err();
        let resume = ModelWorkflowPolicy::from_values(None, Some(invalid)).unwrap_err();
        assert!(goal.contains("must be on_demand or preferred"));
        assert!(resume.contains("must be unknown, user_confirmed or unattended"));
        assert!(!goal.contains("unexpected-private-value"));
        assert!(!resume.contains("unexpected-private-value"));
    }
}

fn workflow_schema() -> Value {
    let schema = crate::tool_runtime::registry::coding_workflow_diagnostic_output_schema_for_test();
    schema["properties"]["output"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .find(|variant| variant["properties"]["detail"]["const"] == "standard")
        .unwrap()["properties"]["workflow"]
        .clone()
}

#[tokio::test]
async fn model_workflow_selects_evolve_independently_and_loads_controls_only_on_request() {
    let schema = workflow_schema();
    let base = ToolRuntime::new_for_tests();
    for (value, expected) in [
        ("self_evolve", DefaultWorkflow::SelfEvolve),
        ("auto", DefaultWorkflow::Auto),
        ("builtin", DefaultWorkflow::Builtin),
    ] {
        let policy = ModelWorkflowPolicy::from_settings(
            Some(value),
            Some("preferred"),
            Some("user_confirmed"),
        )
        .unwrap();
        assert_eq!(policy.workflow, expected);
        assert_eq!(policy.goal, GoalWorkflowPreference::Preferred);
        assert_eq!(policy.mcp_app_resume, McpAppResumeMode::UserConfirmed);
        let runtime = base.clone().with_model_workflow_policy(policy);
        let mut result = ToolResult::ok(json!({}));
        runtime
            .add_requested_context_projection(
                &mut result,
                &[
                    "webcodex.workflow".into(),
                    EVOLVE_WORKFLOW_CONTEXT_KEY.into(),
                ],
                None,
                None,
                Default::default(),
            )
            .await;
        let context = &result.output["context_projection"];
        assert_eq!(context["truncated"], false);
        let workflow = &context["materials"][0]["projection"];
        validate_schema_instance_for_test(workflow, &schema).unwrap();
        let guidance = workflow["model_protocol"]["evolve_workflow"]
            .as_str()
            .unwrap();
        assert!(guidance.starts_with(value));
        assert!(guidance.contains(EVOLVE_WORKFLOW_CONTEXT_KEY));
        assert!(!workflow["model_protocol"]
            .to_string()
            .contains("manage_evolve_run"));
        let chapter = &context["materials"][1]["projection"];
        assert_eq!(chapter["authority"], "model_guidance_only");
        assert_eq!(chapter["selection"], guidance);
        let controls = chapter["controls"].as_str().unwrap();
        assert!(controls.contains("manage_evolve_session"));
        assert!(controls.contains("manage_evolve_run"));
        assert!(controls.contains("session_id"));
        assert!(serde_json::to_vec(chapter).unwrap().len() < 4096);
    }
}

#[test]
fn model_workflow_preferences_fit_workflow_schema_and_keep_goal_rules_optional() {
    let schema = workflow_schema();
    let base =
        builtin_coding_workflow_projection_with_policy(Default::default(), Default::default());
    for preference in [
        GoalWorkflowPreference::OnDemand,
        GoalWorkflowPreference::Preferred,
    ] {
        for mode in [
            McpAppResumeMode::Unknown,
            McpAppResumeMode::UserConfirmed,
            McpAppResumeMode::Unattended,
        ] {
            let policy = ModelWorkflowPolicy {
                goal: preference,
                mcp_app_resume: mode,
                ..Default::default()
            };
            let profiles = [
                CodingGuidanceProfile::Direct,
                CodingGuidanceProfile::HostCodeMode,
            ];
            for profile in profiles {
                let projection = builtin_coding_workflow_projection_with_policy(profile, policy);
                eprintln!(
                    "workflow_bytes preference={preference:?} mode={mode:?} profile={profile:?} default_json={} optional_goal_json={}",
                    serde_json::to_vec(&projection).unwrap().len(),
                    serde_json::to_vec(&policy.goal_workflow_projection()).unwrap().len(),
                );
                validate_schema_instance_for_test(&projection, &schema).unwrap();
                assert_eq!(projection["authority"], "model_guidance_only");
                assert_eq!(projection["guidance"], base["guidance"]);
                assert!(projection.get("roles").is_none());
                assert_eq!(
                    projection["model_protocol"]["coding_guidance"],
                    base["model_protocol"]["coding_guidance"]
                );
                for key in ["goal_continuation", "goal_checkpoint"] {
                    assert!(projection["model_protocol"].get(key).is_none());
                }
                assert!(projection["model_protocol"]["goal_workflow"]
                    .as_str()
                    .unwrap()
                    .contains(GOAL_WORKFLOW_CONTEXT_KEY));
            }
            let details = policy.goal_workflow_projection();
            assert_eq!(details["authority"], "model_guidance_only");
            assert_eq!(details["selection"], policy.goal_selection_guidance());
            let continuation = details["host_interaction"].as_str().unwrap();
            assert_eq!(continuation, policy.mcp_app_resume.guidance());
            assert!(continuation.contains("normal final assistant response now"));
            assert!(continuation.contains("card success is not final"));
            assert!(continuation.contains("without awaiting readiness/follow-up"));
            // Keep the existing startup checkpoint budget in this focused policy gate too.
            assert!(details["checkpoint"].as_str().unwrap().len() <= 480);
            assert!(details["checkpoint"]
                .as_str()
                .unwrap()
                .contains("No Goal means no checkpoint"));
            assert!(details["checkpoint"]
                .as_str()
                .unwrap()
                .contains("exact revision/key"));
            assert!(details["checkpoint"]
                .as_str()
                .unwrap()
                .contains("no gateway or _wc.control fallback"));
            assert!(details["workflow"]
                .as_str()
                .unwrap()
                .contains("prepare_goal_workflow"));
            assert!(details["continuation"]
                .as_str()
                .unwrap()
                .contains("never retry an uncertain prior effect"));
            assert!(serde_json::to_vec(&details).unwrap().len() < 4096);
        }
    }
    let text = base.to_string();
    assert!(
        text.contains("Ordinary implementation, review and multi-step work do not require a Goal")
    );
    assert!(text.contains(GOAL_WORKFLOW_CONTEXT_KEY));
    assert!(
        !text.contains("prepare_goal_workflow"),
        "creation recipe belongs in optional chapter"
    );
    assert!(
        !text.contains("_wc.control.before.goal_progress"),
        "checkpoint recipe belongs in optional chapter"
    );
}

#[test]
fn model_workflow_optional_chapters_do_not_expand_cached_context_schema_examples() {
    assert_eq!(
        crate::tool_runtime::context_projection::context_material_keys_csv(),
        "project.instructions, webcodex.workflow, workflow.resume, jobs.attention, skills.catalog, plugins.catalog, memory.bootstrap"
    );
}
