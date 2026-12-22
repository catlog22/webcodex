//! Closed Evolve CLI lifecycle. The caller supplies the canonical WebCodex
//! Session after authorization. No operation can select a root, Session or actor.

use super::{
    push_opt_flag, push_repeated_flag, validate_positional_text, validate_token_list,
    MAX_LIST_ITEMS,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

// Preserve the exact integers accepted by the Node CLI, including the initial zero.
const MAX_REVISION: u64 = (1 << 53) - 1;
const MAX_DESCRIPTION: usize = 2048;

// Wire spellings and CLI values are identical. Keep the allowlists in one place.
macro_rules! cli_values {
    ($name:ident { $($variant:ident => $value:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        pub enum $name {
            $(#[serde(rename = $value)] $variant,)+
        }
        impl $name {
            fn as_cli_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $value,)+
                }
            }
        }
    };
}

cli_values!(EvolveWorkflowCommand {
    Companion => "ew-companion",
    Init => "ew-init",
    Brainstorm => "ew-brainstorm",
    Grill => "ew-grill",
    Blueprint => "ew-blueprint",
    Roadmap => "ew-roadmap",
    Analyze => "ew-analyze",
    Plan => "ew-plan",
    Execute => "ew-execute",
    Verify => "ew-verify",
    Test => "ew-test",
    AutoTest => "ew-auto-test",
    Review => "ew-review",
    Debug => "ew-debug",
    Retrospective => "ew-retrospective",
});

cli_values!(EvolveRunVerdict { Done => "done", DoneWithConcerns => "done_with_concerns" });
cli_values!(EvolveDecisionVerdict { Proceed => "proceed", Fix => "fix", Escalate => "escalate" });
cli_values!(EvolveRunStatus { Running => "running", Blocked => "blocked", Failed => "failed" });

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum EvolveStepChange {
    Add {
        command: EvolveWorkflowCommand,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after_step: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decision_ref: Option<String>,
    },
    Update {
        command: EvolveWorkflowCommand,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decision_ref: Option<String>,
    },
    /// Skip a pending step, retaining the evidence for the change.
    Delete {
        #[schemars(length(min = 1, max = 32))]
        evidence: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum EvolveSessionOperation {
    Create {
        #[schemars(length(min = 1, max = 80))]
        request_id: String,
        #[schemars(length(min = 1, max = 2048))]
        objective: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        definition_of_done: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[schemars(length(max = 32))]
        chain: Vec<EvolveWorkflowCommand>,
    },
    Step {
        #[schemars(length(min = 1, max = 80))]
        request_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_orchestration_revision: u64,
        #[schemars(length(min = 1, max = 80))]
        step_id: String,
        change: EvolveStepChange,
    },
    Amend {
        #[schemars(length(min = 1, max = 80))]
        request_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_orchestration_revision: u64,
        #[schemars(length(min = 1, max = 2048))]
        objective: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        definition_of_done: Option<String>,
        #[schemars(length(min = 1, max = 32))]
        evidence: Vec<String>,
    },
    Complete {
        #[schemars(length(min = 1, max = 80))]
        request_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_orchestration_revision: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum EvolveRunOperation {
    /// Dispatch only the observed pending step. Evolve allocates the Run ID.
    Create {
        #[schemars(length(min = 1, max = 80))]
        request_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_orchestration_revision: u64,
        #[schemars(length(min = 1, max = 80))]
        step_id: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[schemars(length(max = 32))]
        gates: Vec<String>,
    },
    Complete {
        #[schemars(length(min = 1, max = 80))]
        request_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_orchestration_revision: u64,
        #[schemars(length(min = 1, max = 80))]
        run_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_run_revision: u64,
        #[schemars(length(min = 1, max = 2048))]
        summary: String,
        verdict: EvolveRunVerdict,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[schemars(length(max = 32))]
        gates: Vec<String>,
    },
    /// Resolve the pending Session decision by its exact decision ID.
    Decide {
        #[schemars(length(min = 1, max = 80))]
        request_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_orchestration_revision: u64,
        #[schemars(length(min = 1, max = 80))]
        decision_id: String,
        verdict: EvolveDecisionVerdict,
        #[schemars(length(min = 1, max = 2048))]
        summary: String,
        /// Only a fix may reopen a previous executable step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_step: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[schemars(length(max = 32))]
        evidence: Vec<String>,
    },
    Transition {
        #[schemars(length(min = 1, max = 80))]
        request_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_orchestration_revision: u64,
        #[schemars(length(min = 1, max = 80))]
        run_id: String,
        #[schemars(range(max = MAX_REVISION))]
        expected_run_revision: u64,
        status: EvolveRunStatus,
        #[schemars(length(min = 1, max = 2048))]
        reason: String,
    },
}

pub(super) fn validate_session(id: &str) -> Result<(), &'static str> {
    if !crate::workflow_session_contract::is_valid_session_id(id) {
        return Err("workflow requires a canonical WebCodex Session ID");
    }
    Ok(())
}

// Match Evolve workflowId, including its reserved device and object names.
// Never trim selectors or reinterpret a path, flag, or relative alias as an ID.
pub(super) fn validate_id(id: &str) -> Result<(), &'static str> {
    if id.len() > 80
        || !id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err("workflow IDs require 1 to 80 ASCII letters, digits, hyphens or underscores, starting with a letter or digit");
    }
    let lower = id.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "con" | "prn" | "aux" | "nul" | "constructor" | "prototype"
    ) || matches!(
        lower.as_bytes(),
        [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
    ) {
        return Err("reserved workflow ID");
    }
    Ok(())
}

fn validate_revision(revision: u64) -> Result<(), &'static str> {
    if revision > MAX_REVISION {
        return Err("workflow revision exceeds the exact integer range");
    }
    Ok(())
}

fn validate_evidence(evidence: &[String]) -> Result<(), &'static str> {
    if evidence.is_empty() {
        return Err("supply evidence for the approved workflow change");
    }
    validate_token_list(evidence)
}

fn validate_gates(gates: &[String]) -> Result<(), &'static str> {
    if gates.len() > MAX_LIST_ITEMS {
        return Err("too many workflow gates");
    }
    gates.iter().try_for_each(|gate| validate_id(gate))
}

// A request ID belongs to one exact intent. Omitting --request-id would let
// Evolve synthesize a different identity on a retry.
struct Mutation<'a> {
    request_id: &'a str,
    revision: Option<u64>,
}

impl Mutation<'_> {
    fn validate(&self) -> Result<(), &'static str> {
        validate_id(self.request_id)?;
        if let Some(revision) = self.revision {
            validate_revision(revision)?;
        }
        Ok(())
    }

    fn append(&self, args: &mut Vec<String>, root: &str, session: &str) {
        let selector = if self.revision.is_some() {
            "--session"
        } else {
            "--id"
        };
        args.extend(
            [
                selector,
                session,
                "--root",
                root,
                "--actor",
                "webcodex",
                "--request-id",
                self.request_id,
            ]
            .map(String::from),
        );
        if let Some(revision) = self.revision {
            args.extend([
                "--expected-orchestration-revision".into(),
                revision.to_string(),
            ]);
        }
    }
}

impl EvolveSessionOperation {
    pub fn action_name(&self) -> &'static str {
        match self {
            Self::Create { .. } => "session_create",
            Self::Step { .. } => "session_step",
            Self::Amend { .. } => "session_amend",
            Self::Complete { .. } => "session_complete",
        }
    }

    fn mutation(&self) -> Mutation<'_> {
        match self {
            Self::Create { request_id, .. } => Mutation {
                request_id,
                revision: None,
            },
            Self::Step {
                request_id,
                expected_orchestration_revision,
                ..
            }
            | Self::Amend {
                request_id,
                expected_orchestration_revision,
                ..
            }
            | Self::Complete {
                request_id,
                expected_orchestration_revision,
            } => Mutation {
                request_id,
                revision: Some(*expected_orchestration_revision),
            },
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        self.mutation().validate()?;
        match self {
            Self::Create {
                objective,
                definition_of_done,
                ..
            }
            | Self::Amend {
                objective,
                definition_of_done,
                ..
            } => {
                validate_positional_text(objective, MAX_DESCRIPTION)?;
                if let Some(definition) = definition_of_done {
                    validate_positional_text(definition, MAX_DESCRIPTION)?;
                }
                if let Self::Create { chain, .. } = self {
                    if chain.len() > MAX_LIST_ITEMS {
                        return Err("too many workflow steps");
                    }
                }
                if let Self::Amend { evidence, .. } = self {
                    validate_evidence(evidence)?;
                }
            }
            Self::Step {
                step_id, change, ..
            } => {
                validate_id(step_id)?;
                match change {
                    EvolveStepChange::Add {
                        decision_ref,
                        after_step,
                        ..
                    } => {
                        if let Some(id) = after_step {
                            validate_id(id)?;
                        }
                        if let Some(id) = decision_ref {
                            validate_id(id)?;
                        }
                    }
                    EvolveStepChange::Update { decision_ref, .. } => {
                        if let Some(id) = decision_ref {
                            validate_id(id)?;
                        }
                    }
                    EvolveStepChange::Delete { evidence } => validate_evidence(evidence)?,
                }
            }
            Self::Complete { .. } => {}
        }
        Ok(())
    }

    pub(super) fn build_cli_args(&self, root: &str, session: &str) -> Vec<String> {
        let mut args = vec!["session".into()];
        match self {
            Self::Create {
                objective,
                definition_of_done,
                chain,
                ..
            } => {
                args.extend(["create".into(), objective.trim().into()]);
                push_opt_flag(
                    &mut args,
                    "--definition-of-done",
                    definition_of_done.as_deref(),
                );
                for step in chain {
                    args.extend(["--chain".into(), step.as_cli_str().into()]);
                }
            }
            Self::Step {
                step_id, change, ..
            } => {
                args.push("step".into());
                match change {
                    EvolveStepChange::Add {
                        command,
                        after_step,
                        decision_ref,
                    } => {
                        args.extend([
                            "add".into(),
                            "--command".into(),
                            command.as_cli_str().into(),
                        ]);
                        push_opt_flag(&mut args, "--after-step", after_step.as_deref());
                        push_opt_flag(&mut args, "--decision-ref", decision_ref.as_deref());
                    }
                    EvolveStepChange::Update {
                        command,
                        decision_ref,
                    } => {
                        args.extend([
                            "update".into(),
                            "--command".into(),
                            command.as_cli_str().into(),
                        ]);
                        push_opt_flag(&mut args, "--decision-ref", decision_ref.as_deref());
                    }
                    EvolveStepChange::Delete { evidence } => {
                        args.push("delete".into());
                        push_repeated_flag(&mut args, "--evidence", evidence);
                    }
                }
                args.extend(["--step-id".into(), step_id.clone()]);
            }
            Self::Amend {
                objective,
                definition_of_done,
                evidence,
                ..
            } => {
                args.extend(["amend".into(), objective.trim().into()]);
                push_opt_flag(
                    &mut args,
                    "--definition-of-done",
                    definition_of_done.as_deref(),
                );
                push_repeated_flag(&mut args, "--evidence", evidence);
            }
            Self::Complete { .. } => args.push("complete".into()),
        }
        self.mutation().append(&mut args, root, session);
        args
    }
}

impl EvolveRunOperation {
    pub fn action_name(&self) -> &'static str {
        match self {
            Self::Create { .. } => "run_create",
            Self::Complete { .. } => "run_complete",
            Self::Decide { .. } => "run_decide",
            Self::Transition { .. } => "run_transition",
        }
    }

    fn mutation(&self) -> Mutation<'_> {
        match self {
            Self::Create {
                request_id,
                expected_orchestration_revision,
                ..
            }
            | Self::Complete {
                request_id,
                expected_orchestration_revision,
                ..
            }
            | Self::Decide {
                request_id,
                expected_orchestration_revision,
                ..
            }
            | Self::Transition {
                request_id,
                expected_orchestration_revision,
                ..
            } => Mutation {
                request_id,
                revision: Some(*expected_orchestration_revision),
            },
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        self.mutation().validate()?;
        match self {
            Self::Create { step_id, gates, .. } => {
                validate_id(step_id)?;
                validate_gates(gates)
            }
            Self::Complete {
                run_id,
                expected_run_revision,
                summary,
                gates,
                ..
            } => {
                validate_run(run_id, *expected_run_revision)?;
                validate_positional_text(summary, MAX_DESCRIPTION)?;
                validate_gates(gates)
            }
            Self::Decide {
                decision_id,
                verdict,
                summary,
                target_step,
                evidence,
                ..
            } => {
                validate_id(decision_id)?;
                validate_positional_text(summary, MAX_DESCRIPTION)?;
                if let Some(id) = target_step {
                    if *verdict != EvolveDecisionVerdict::Fix {
                        return Err("only a fix decision may set target_step");
                    }
                    validate_id(id)?;
                }
                validate_token_list(evidence)
            }
            Self::Transition {
                run_id,
                expected_run_revision,
                reason,
                ..
            } => {
                validate_run(run_id, *expected_run_revision)?;
                validate_positional_text(reason, MAX_DESCRIPTION)
            }
        }
    }

    pub(super) fn build_cli_args(&self, root: &str, session: &str) -> Vec<String> {
        let mut args = vec!["run".into()];
        match self {
            Self::Create { step_id, gates, .. } => {
                args.extend(["create".into(), "--step-id".into(), step_id.clone()]);
                push_repeated_flag(&mut args, "--gate", gates);
            }
            Self::Complete {
                run_id,
                expected_run_revision,
                summary,
                verdict,
                gates,
                ..
            } => {
                args.extend([
                    "complete".into(),
                    run_id.clone(),
                    "--expected-run-revision".into(),
                    expected_run_revision.to_string(),
                    "--summary".into(),
                    summary.trim().into(),
                    "--verdict".into(),
                    verdict.as_cli_str().into(),
                ]);
                push_repeated_flag(&mut args, "--gate", gates);
            }
            Self::Decide {
                decision_id,
                verdict,
                summary,
                target_step,
                evidence,
                ..
            } => {
                args.extend([
                    "decide".into(),
                    decision_id.clone(),
                    "--verdict".into(),
                    verdict.as_cli_str().into(),
                    "--summary".into(),
                    summary.trim().into(),
                ]);
                push_opt_flag(&mut args, "--target-step", target_step.as_deref());
                push_repeated_flag(&mut args, "--evidence", evidence);
            }
            Self::Transition {
                run_id,
                expected_run_revision,
                status,
                reason,
                ..
            } => {
                args.extend([
                    "transition".into(),
                    run_id.clone(),
                    status.as_cli_str().into(),
                    "--expected-run-revision".into(),
                    expected_run_revision.to_string(),
                    "--reason".into(),
                    reason.trim().into(),
                ]);
            }
        }
        self.mutation().append(&mut args, root, session);
        args
    }
}

fn validate_run(id: &str, revision: u64) -> Result<(), &'static str> {
    validate_id(id)?;
    if !id
        .strip_prefix("run-")
        .is_some_and(|suffix| !suffix.is_empty())
    {
        return Err("use the exact run- ID returned by Evolve");
    }
    validate_revision(revision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evolve_knowledge::{EvolveKnowledgeOperation, EvolveKnowledgeRequest};
    use serde_json::{json, Value};

    const SESSION: &str = "wc_sess_0123456789abcdef";
    const PROJECT: &str = "agent:r:p";

    fn workflow(surface: &str, operation: Value) -> EvolveKnowledgeOperation {
        serde_json::from_value(json!({
            "surface":surface, "payload":{"session_id":SESSION,"operation":operation}
        }))
        .unwrap()
    }

    #[test]
    fn startup_and_status_require_identity_and_only_observe_the_bound_project() {
        let mut request = EvolveKnowledgeRequest {
            project_id: PROJECT.into(),
            expected_project_identity: None,
            operation: EvolveKnowledgeOperation::Startup {
                query: "project rules".into(),
                only_managed: true,
            },
            timeout_secs: None,
        };
        assert!(request.validate().is_err());
        for invalid in ["0".repeat(63), "z".repeat(64)] {
            request.expected_project_identity = Some(invalid);
            assert!(request.validate().is_err());
        }
        request.expected_project_identity = Some("a".repeat(64));
        request.validate().unwrap();
        assert!(request.operation.is_workflow());
        assert!(!request.operation.is_mutation());
        assert_eq!(request.operation.action_name(), "search_context");
        assert_eq!(
            request.operation.build_cli_args("/repo"),
            [
                "search",
                "project rules",
                "--root",
                "/repo",
                "--mode",
                "context",
                "--from",
                "kb",
                "--scope",
                "project",
                "--limit",
                "5",
            ]
        );
        request.operation = EvolveKnowledgeOperation::session_status(SESSION.into());
        request.validate().unwrap();
        assert!(!request.operation.is_mutation());
        assert!(request.operation.requires_project_write());
        assert_eq!(request.operation.action_name(), "session_status");
        assert_eq!(
            request.operation.build_cli_args("/repo"),
            ["session", "get", "--session", SESSION, "--root", "/repo",]
        );
        request.operation = EvolveKnowledgeOperation::session_status("~s1".into());
        assert!(request.validate().is_err());
        request.operation = EvolveKnowledgeOperation::Startup {
            query: "--root".into(),
            only_managed: false,
        };
        assert!(request.validate().is_err());
    }

    #[test]
    fn workflow_argv_is_literal_scoped_and_fenced() {
        let create = workflow(
            "session",
            json!({
                "action":"create","request_id":"r1","objective":"fix $(echo x) & review",
                "chain":["ew-plan","ew-execute"]
            }),
        );
        create.validate().unwrap();
        assert_eq!(
            create.build_cli_args("/repo"),
            [
                "session",
                "create",
                "fix $(echo x) & review",
                "--chain",
                "ew-plan",
                "--chain",
                "ew-execute",
                "--id",
                SESSION,
                "--root",
                "/repo",
                "--actor",
                "webcodex",
                "--request-id",
                "r1",
            ]
        );
        for (surface, mut input, expected) in [
            (
                "session",
                json!({"action":"step","step_id":"review","change":{
                    "action":"add","command":"ew-review","after_step":"ew-plan-1","decision_ref":"d1"
                }}),
                vec![
                    "session",
                    "step",
                    "add",
                    "--command",
                    "ew-review",
                    "--after-step",
                    "ew-plan-1",
                    "--decision-ref",
                    "d1",
                    "--step-id",
                    "review",
                ],
            ),
            (
                "session",
                json!({"action":"step","step_id":"review","change":{
                    "action":"update","command":"ew-verify"
                }}),
                vec![
                    "session",
                    "step",
                    "update",
                    "--command",
                    "ew-verify",
                    "--step-id",
                    "review",
                ],
            ),
            (
                "session",
                json!({"action":"step","step_id":"review","change":{
                    "action":"delete","evidence":["approved"]
                }}),
                vec![
                    "session",
                    "step",
                    "delete",
                    "--evidence",
                    "approved",
                    "--step-id",
                    "review",
                ],
            ),
            (
                "session",
                json!({"action":"amend","objective":"new","evidence":["approval"]}),
                vec!["session", "amend", "new", "--evidence", "approval"],
            ),
            (
                "session",
                json!({"action":"complete"}),
                vec!["session", "complete"],
            ),
            (
                "run",
                json!({"action":"create","step_id":"ew-plan-1"}),
                vec!["run", "create", "--step-id", "ew-plan-1"],
            ),
            (
                "run",
                json!({"action":"complete","run_id":"run-001","expected_run_revision":0,
                "summary":"done","verdict":"done","gates":["plan-checked"]}),
                vec![
                    "run",
                    "complete",
                    "run-001",
                    "--expected-run-revision",
                    "0",
                    "--summary",
                    "done",
                    "--verdict",
                    "done",
                    "--gate",
                    "plan-checked",
                ],
            ),
            (
                "run",
                json!({"action":"transition","run_id":"run-001","expected_run_revision":2,
                "status":"blocked","reason":"pending"}),
                vec![
                    "run",
                    "transition",
                    "run-001",
                    "blocked",
                    "--expected-run-revision",
                    "2",
                    "--reason",
                    "pending",
                ],
            ),
            (
                "run",
                json!({"action":"decide","decision_id":"d1","summary":"revise","verdict":"fix","target_step":"ew-plan-1"}),
                vec![
                    "run",
                    "decide",
                    "d1",
                    "--verdict",
                    "fix",
                    "--summary",
                    "revise",
                    "--target-step",
                    "ew-plan-1",
                ],
            ),
        ] {
            input["request_id"] = json!("r2");
            input["expected_orchestration_revision"] = json!(0);
            let op = workflow(surface, input);
            op.validate().unwrap();
            assert!(op.is_workflow() && op.is_mutation() && !op.writes_formal_wiki());
            let args = op.build_cli_args("/repo");
            assert_eq!(args[..expected.len()], expected);
            assert_eq!(
                args[expected.len()..],
                [
                    "--session",
                    SESSION,
                    "--root",
                    "/repo",
                    "--actor",
                    "webcodex",
                    "--request-id",
                    "r2",
                    "--expected-orchestration-revision",
                    "0",
                ]
            );
        }
    }

    #[test]
    fn workflow_rejects_ambiguous_selectors_stale_shapes_and_unbounded_arguments() {
        let valid = json!({"action":"transition","request_id":"t1","expected_orchestration_revision":1,
            "run_id":"run-001","expected_run_revision":0,"status":"blocked","reason":"waiting"});
        for (key, value) in [
            ("request_id", json!("CON")),
            ("request_id", json!("a".repeat(81))),
            ("run_id", json!("latest")),
            ("run_id", json!("run-001 ")),
            ("run_id", json!("run-../x")),
            ("reason", json!(" --root")),
            ("reason", json!("a".repeat(MAX_DESCRIPTION + 1))),
            ("expected_orchestration_revision", json!(MAX_REVISION + 1)),
            ("expected_run_revision", json!(MAX_REVISION + 1)),
        ] {
            let mut invalid = valid.clone();
            invalid[key] = value;
            assert!(workflow("run", invalid).validate().is_err(), "{key}");
        }
        let mut request = EvolveKnowledgeRequest {
            project_id: PROJECT.into(),
            timeout_secs: None,
            expected_project_identity: None,
            operation: workflow("run", valid),
        };
        assert!(request.validate().is_err());
        request.expected_project_identity = Some("1".repeat(64));
        request.validate().unwrap();
        if let EvolveKnowledgeOperation::Run { session_id, .. } = &mut request.operation {
            *session_id = "unbound".into();
        }
        assert!(request.validate().is_err());
        let invalid = workflow(
            "run",
            json!({"action":"create","request_id":"r1","expected_orchestration_revision":1,
            "step_id":"pending","gates":vec!["g"; MAX_LIST_ITEMS + 1]}),
        );
        assert!(invalid.validate().is_err());
        let invalid = workflow(
            "session",
            json!({"action":"amend","request_id":"r1","expected_orchestration_revision":1,
            "objective":"new","evidence":[]}),
        );
        assert!(invalid.validate().is_err());
    }
}
