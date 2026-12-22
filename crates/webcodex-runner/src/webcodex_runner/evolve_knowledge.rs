//! Runner admission for project-bound Evolve operations.

use super::config::RunnerPolicy;
use super::output::CommandResult;
use super::projects::{
    find_project_shell_context_by_id, find_unique_enabled_project, project_root_fingerprint,
};
use super::shell::{canonicalize_existing, cwd_allowed};
use std::path::Path;
use std::time::Instant;
use webcodex_core::evolve_knowledge::{EvolveKnowledgeRequest, EvolveKnowledgeResponse};
use webcodex_core::runner_protocol::workflow_project_identity;
use webcodex_workspace::evolve_knowledge::execute;

fn serialize_command_result(started: Instant, response: &EvolveKnowledgeResponse) -> CommandResult {
    CommandResult {
        exit_code: Some(0),
        stdout: Some(
            serde_json::to_string(response).expect("typed Evolve response is serializable"),
        ),
        stderr: None,
        duration_ms: Some(started.elapsed().as_millis() as u64),
        error: None,
    }
}

pub(crate) fn handle_evolve_knowledge_request(
    policy: &RunnerPolicy,
    project_registry_dir: &Path,
    request: &EvolveKnowledgeRequest,
) -> CommandResult {
    let started = Instant::now();
    let action = request.operation.action_name();
    let reject = |kind: &str, message: &str| {
        serialize_command_result(
            started,
            &EvolveKnowledgeResponse {
                ok: false,
                action: action.to_string(),
                exit_code: None,
                data: None,
                text: None,
                stderr: Some(message.to_string()),
                error_kind: Some(kind.to_string()),
                truncated: false,
                state_changed: Some(false),
            },
        )
    };
    if let Err(reason) = request.validate() {
        return reject("invalid_arguments", reason);
    }
    let project = if request.expected_project_identity.is_some() {
        // Exactly one live incarnation, without a Git/status probe or registry
        // migration. The request has already required this fence for workflows.
        find_unique_enabled_project(project_registry_dir, &request.project_id).map(|project| {
            (
                project.path,
                project.allow_patch,
                project.registration_incarnation,
            )
        })
    } else {
        find_project_shell_context_by_id(project_registry_dir, &request.project_id)
            .map(|project| (project.path, project.allow_patch, None))
    };
    let Some((path, allow_patch, incarnation)) = project else {
        return reject(
            "unknown_project",
            "Target Project registration is unavailable or ambiguous.",
        );
    };
    let Ok(root) = canonicalize_existing(Path::new(&path)) else {
        return reject(
            "invalid_project_path",
            "Registered Project root is unavailable.",
        );
    };
    if !root.is_dir() || cwd_allowed(policy, &root).is_err() {
        return reject(
            "project_path_denied",
            "Registered Project root is unavailable or outside Runner allowed roots.",
        );
    }
    if let Some(expected) = &request.expected_project_identity {
        let actual = workflow_project_identity(
            Some(&project_root_fingerprint(&root)),
            &path,
            incarnation.as_deref(),
        );
        if actual.as_ref() != Some(expected) {
            return reject(
                "project_identity_mismatch",
                "Target Project registration or canonical root has changed.",
            );
        }
    }
    // Even "session get" opens the workflow SQLite database for writing.
    if !allow_patch && request.operation.requires_project_write() {
        return reject(
            "project_read_only",
            "Target Project does not allow mutations (allow_patch=false).",
        );
    }
    let timeout = request
        .effective_timeout_secs()
        .min(policy.max_timeout_secs);
    let response = execute(&root, &request.operation, timeout);
    serialize_command_result(started, &response)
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
    fn workflow_rechecks_root_incarnation_and_write_authority_before_launch() {
        use webcodex_core::evolve_knowledge::EvolveSessionOperation;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let other = tmp.path().join("other");
        let registry = tmp.path().join("registry");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&other).unwrap();
        let policy = RunnerPolicy {
            allowed_roots: vec![tmp.path().canonicalize().unwrap()],
            ..RunnerPolicy::default()
        };
        let register = |path: &Path, incarnation: &str| {
            write_project_registration(&registry, "demo", path, false);
            let file = registry.join("demo.toml");
            let mut record = fs::read_to_string(&file).unwrap();
            record.push_str(&format!("registration_incarnation = \"{incarnation}\"\n"));
            fs::write(file, record).unwrap();
        };
        let incarnation = uuid::Uuid::new_v4().to_string();
        register(&root, &incarnation);
        let mut request = EvolveKnowledgeRequest {
            project_id: "demo".into(),
            expected_project_identity: workflow_project_identity(
                Some(&project_root_fingerprint(&root.canonicalize().unwrap())),
                &root.to_string_lossy(),
                Some(&incarnation),
            ),
            operation: EvolveKnowledgeOperation::Startup {
                query: "planner".into(),
                only_managed: true,
            },
            timeout_secs: Some(1),
        };
        let assert_rejected = |request: &EvolveKnowledgeRequest, kind: &str| {
            let result =
                decode_response(handle_evolve_knowledge_request(&policy, &registry, request));
            assert_eq!(result.error_kind.as_deref(), Some(kind));
            assert_eq!(result.state_changed, Some(false));
        };
        assert_rejected(&request, "evolve_unmanaged");
        register(&root, &uuid::Uuid::new_v4().to_string());
        assert_rejected(&request, "project_identity_mismatch");
        register(&other, &incarnation);
        assert_rejected(&request, "project_identity_mismatch");
        register(&root, &incarnation);
        request.operation = EvolveKnowledgeOperation::Session {
            session_id: "wc_sess_0123456789abcdef0123456789abcdef".into(),
            operation: EvolveSessionOperation::Create {
                request_id: "create".into(),
                objective: "Must not launch".into(),
                definition_of_done: None,
                chain: Vec::new(),
            },
        };
        assert_rejected(&request, "project_read_only");
        request.operation = EvolveKnowledgeOperation::session_status("session-1".into());
        assert_rejected(&request, "project_read_only");
        request.expected_project_identity = None;
        assert_rejected(&request, "invalid_arguments");
        assert!(!root.join(".evolve").exists());
        assert!(!other.join(".evolve").exists());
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
            expected_project_identity: None,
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
            expected_project_identity: None,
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
        if !webcodex_workspace::evolve_knowledge::installed_cli_available() {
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
            expected_project_identity: None,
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
            expected_project_identity: None,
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
            expected_project_identity: None,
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
            expected_project_identity: None,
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
            expected_project_identity: None,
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
