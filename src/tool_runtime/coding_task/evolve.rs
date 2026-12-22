//! Project-local workflow observations. The Runner owns CLI availability and
//! rechecks the registration. These observations never create a Session or Run.
use super::*;
use crate::model_workflow::DefaultWorkflow;
use webcodex_core::evolve_knowledge::{EvolveKnowledgeOperation, EvolveKnowledgeResponse};

const STARTUP_TIMEOUT_SECS: u64 = 6;
const MAX_GATE_BYTES: usize = 2048;
const MAX_HITS: usize = 5;

impl ToolRuntime {
    pub(super) async fn evolve_startup_context(
        &self,
        project: &ResolvedProject,
        instruction: &str,
        auth: Option<&AuthContext>,
    ) -> Option<Value> {
        let workflow = self.model_workflow_policy.workflow;
        if workflow == DefaultWorkflow::Builtin || !can_read_project(auth) {
            return None;
        }
        let operation = EvolveKnowledgeOperation::Startup {
            query: search_terms(instruction),
            only_managed: workflow == DefaultWorkflow::Auto,
        };
        let result = self
            .execute_evolve(project, operation, Some(STARTUP_TIMEOUT_SECS), auth)
            .await;
        match result {
            Ok(response) if response.error_kind.as_deref() == Some("evolve_unmanaged") => None,
            Ok(response) => Some(gate_projection(response)),
            Err(_) if workflow == DefaultWorkflow::Auto => None,
            Err(_) => Some(unavailable("workflow_unavailable")),
        }
    }

    pub(super) async fn evolve_follow_up(
        &self,
        project: &ResolvedProject,
        session_id: &str,
        auth: Option<&AuthContext>,
    ) -> Option<Value> {
        // The CLI opens its workflow database with SQLite bookkeeping enabled.
        if !project.config.allow_patch
            || !can_read_project(auth)
            || auth.is_some_and(|auth| !auth.has_scope(crate::auth::SCOPE_PROJECT_WRITE))
            || self
                .sessions
                .guard_denial(
                    session_id,
                    sessions::session_tool_contract("manage_evolve_session"),
                )
                .is_some()
        {
            return None;
        }
        let operation = EvolveKnowledgeOperation::session_status(session_id.into());
        let response = self
            .execute_evolve(project, operation, Some(STARTUP_TIMEOUT_SECS), auth)
            .await
            .ok()?;
        // No inference from a missing or incomplete read, and no implicit
        // closeout. Only the same exact, open Evolve Session can be surfaced.
        let data = response.data?;
        if !response.ok
            || response.truncated
            || data["id"].as_str() != Some(session_id)
            || data["status"] != "open"
        {
            return None;
        }
        let revision = data["orchestration_revision"].as_u64()?;
        Some(
            json!({ "session_id": session_id, "status": "open", "orchestration_revision": revision }),
        )
    }
}

fn can_read_project(auth: Option<&AuthContext>) -> bool {
    auth.is_none_or(|auth| auth.has_scope(crate::auth::SCOPE_PROJECT_READ))
}

// The task brief is neither a shell expression nor a CLI argument. Select
// bounded search terms, dropping URLs, path names, flags and assignments.
fn search_terms(instruction: &str) -> String {
    let terms: Vec<_> = instruction
        .split_whitespace()
        .filter(|term| {
            (2..=24).contains(&term.chars().count())
                && term.chars().all(char::is_alphabetic)
                && !matches!(
                    term.to_ascii_lowercase().as_str(),
                    "the" | "and" | "for" | "please" | "this" | "with"
                )
        })
        .take(3)
        .collect();
    if terms.is_empty() {
        "project".to_string()
    } else {
        terms.join(" ")
    }
}

fn unavailable(reason: &str) -> Value {
    json!({"available":false, "error_kind":reason})
}

fn gate_projection(response: EvolveKnowledgeResponse) -> Value {
    if !response.ok {
        return unavailable("knowledge_search_failed");
    }
    let Some(data) = response
        .data
        .filter(|v| v["schema_version"] == "evolve-context/1.0")
    else {
        return unavailable("knowledge_response_invalid");
    };
    let mut hits = Vec::new();
    let mut incomplete = response.truncated || data.get("constraints_notice").is_some();
    for group in ["constraints", "references", "episodic"] {
        let Some(entries) = data[group].as_array() else {
            incomplete = true;
            continue;
        };
        for entry in entries {
            if hits.len() == MAX_HITS {
                incomplete = true;
                break;
            }
            let Some(id) = entry["id"].as_str().filter(|id| {
                !id.is_empty()
                    && id.len() <= 80
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-:.".contains(&b))
            }) else {
                incomplete = true;
                continue;
            };
            if entry["scope"] != "project" {
                incomplete = true;
                continue;
            }
            // Allowlist identifiers, never inject memory bodies, arbitrary CLI
            // output, local paths or the request text into startup or its audit.
            let mut hit = json!({"id":id, "group":group});
            if entry["recordKind"] == "fuzzy" {
                hit["fuzzy"] = json!(true);
            }
            if entry["truncated"] == true {
                hit["truncated"] = json!(true);
            }
            hits.push(hit);
        }
    }
    let mut gate = json!({"available":true, "hits":hits});
    if incomplete {
        gate["incomplete"] = json!(true);
    }
    if crate::json_measurement::serialized_json_len(&gate).is_ok_and(|size| size <= MAX_GATE_BYTES)
    {
        gate
    } else {
        unavailable("knowledge_response_invalid")
    }
}
