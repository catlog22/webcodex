//! Typed contracts and safe CLI argument builders for `self-evolving-workflow`
//! (`evolve`) project knowledge governance.
//!
//! All formal Wiki mutations remain governed: staging operations never pass
//! `--apply`, and formal publish/apply operations require explicit
//! `confirm_human_approval = true` plus canonical fixed IDs.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod workflow;
pub use workflow::*;

pub const EVOLVE_KNOWLEDGE_REQUEST_KIND: &str = "evolve_knowledge";
pub const EVOLVE_KNOWLEDGE_REQUEST_MAX_BYTES: usize = 64 * 1024;
pub const EVOLVE_KNOWLEDGE_RESPONSE_MAX_BYTES: usize = 256 * 1024;
pub const EVOLVE_KNOWLEDGE_DEFAULT_TIMEOUT_SECS: u64 = 30;
pub const EVOLVE_KNOWLEDGE_MAX_TIMEOUT_SECS: u64 = 120;

const MAX_SHORT_FIELD_CHARS: usize = 512;
const MAX_TEXT_FIELD_CHARS: usize = 16 * 1024;
const MAX_LIST_ITEMS: usize = 32;
const MAX_LIST_LIMIT: usize = 200;
const MAX_LIST_PAGE: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveKnowledgeScope {
    Local,
    Project,
    Global,
}

impl EvolveKnowledgeScope {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Project => "project",
            Self::Global => "global",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveKnowledgeFormat {
    Json,
    Compact,
}

impl EvolveKnowledgeFormat {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Compact => "compact",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveSearchFrom {
    All,
    Kb,
    Code,
}

impl EvolveSearchFrom {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Kb => "kb",
            Self::Code => "code",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveRecordKind {
    Episodic,
    Reference,
    Constraint,
}

impl EvolveRecordKind {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Episodic => "episodic",
            Self::Reference => "reference",
            Self::Constraint => "constraint",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveWikiKind {
    Reference,
    Constraint,
}

impl EvolveWikiKind {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Reference => "reference",
            Self::Constraint => "constraint",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveMemoryTier {
    Top,
    Hot,
    Warm,
    Fuzzy,
    Deep,
    All,
}

impl EvolveMemoryTier {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Hot => "hot",
            Self::Warm => "warm",
            Self::Fuzzy => "fuzzy",
            Self::Deep => "deep",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveRecordStatus {
    Active,
    Deprecated,
    NeedsReview,
    All,
}

impl EvolveRecordStatus {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Deprecated => "deprecated",
            Self::NeedsReview => "needs_review",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveCloseoutState {
    Open,
    Pending,
    Running,
    Failed,
    Done,
    All,
}

impl EvolveCloseoutState {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Failed => "failed",
            Self::Done => "done",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveFeedbackOutcome {
    Adopted,
    Helpful,
    Ineffective,
    Conflict,
}

impl EvolveFeedbackOutcome {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Adopted => "adopted",
            Self::Helpful => "helpful",
            Self::Ineffective => "ineffective",
            Self::Conflict => "conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveConsolidateMode {
    Auto,
    Extractive,
    Llm,
}

impl EvolveConsolidateMode {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Extractive => "extractive",
            Self::Llm => "llm",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvolveSessionListStatus {
    Open,
    Completed,
    All,
}

impl EvolveSessionListStatus {
    pub const fn as_cli_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Completed => "completed",
            Self::All => "all",
        }
    }
}

/// Strip Windows extended-length verbatim path prefixes (`\\?\C:\...` -> `C:\...`
/// and `\\?\UNC\server\share` -> `\\server\share`) before passing paths to external
/// Node/Python CLIs whose pure-JS `realpathSync` rejects verbatim drive prefixes.
pub fn normalize_external_cli_path(path: &std::path::Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw
        .strip_prefix(r"\\?\UNC\")
        .or_else(|| raw.strip_prefix(r"\\?\unc\"))
    {
        return format!(r"\\{unc}");
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        let bytes = rest.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return rest.to_string();
        }
    }
    raw.into_owned()
}

/// Return true when `project_root` is itself a built `self-evolving-workflow`
/// source checkout with a regular `dist/workflow-cli.js` entrypoint.
pub fn is_self_hosting_evolve_checkout(
    project_root: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let pkg_path = project_root.join("package.json");
    let pkg_meta = std::fs::symlink_metadata(&pkg_path).ok()?;
    if !pkg_meta.file_type().is_file() || pkg_meta.len() > 256 * 1024 {
        return None;
    }
    let cli_path = project_root.join("dist").join("workflow-cli.js");
    let cli_meta = std::fs::symlink_metadata(&cli_path).ok()?;
    if !cli_meta.file_type().is_file() {
        return None;
    }
    let pkg_raw = std::fs::read_to_string(&pkg_path).ok()?;
    let parsed: Value = serde_json::from_str(&pkg_raw).ok()?;
    if parsed.get("name").and_then(Value::as_str) == Some("self-evolving-workflow") {
        Some(cli_path)
    } else {
        None
    }
}

/// Pure read-only `evolve` knowledge operations (Knowledge Gate, fuzzy
/// drilldown, closeout/candidate inspection, lineage, conflicts, analytics,
/// read-only lint, and doctor).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum EvolveKnowledgeReadOperation {
    /// Knowledge Gate context retrieval (`evolve search <query> --mode context`).
    SearchContext {
        query: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<EvolveSearchFrom>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        paths: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        categories: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        memory_session: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reads_path: Option<String>,
        #[serde(default)]
        expand_fuzzy: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<EvolveKnowledgeFormat>,
    },
    /// Knowledge-only search, including `--within <fuzzy-id>` drilldown (`evolve kb search`).
    KbSearch {
        query: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<EvolveRecordKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        within: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tier: Option<EvolveMemoryTier>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        record_type: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reads_path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<EvolveKnowledgeFormat>,
    },
    /// Read full knowledge records, fuzzy members, or lineage (`evolve kb get`).
    KbGet {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ids: Vec<String>,
        #[serde(default)]
        resolved: bool,
        #[serde(default)]
        members: bool,
        #[serde(default)]
        history: bool,
        #[serde(default)]
        sources: bool,
        #[serde(default)]
        lineage: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pick: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_search: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reads_path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<EvolveKnowledgeFormat>,
    },
    /// List knowledge records with filters and pagination (`evolve kb list`).
    KbList {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<EvolveRecordKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tier: Option<EvolveMemoryTier>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<EvolveRecordStatus>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        categories: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<EvolveKnowledgeFormat>,
    },
    /// List dynamic episodic topics and tier counts (`evolve kb topics`).
    KbTopics {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Inspect staged Wiki proposals and application receipts (`evolve kb changes`).
    KbChanges {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        change_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Inspect durable Session closeout jobs (`evolve kb closeouts`).
    KbCloseouts {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<EvolveCloseoutState>,
    },
    /// Show extracted review candidates for a closeout receipt (`evolve kb candidates show`).
    KbCandidatesShow {
        receipt_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_project: Option<String>,
    },
    /// Inspect supersession, merge, and promotion lineage (`evolve kb lineage`).
    KbLineage { id: String },
    /// List recorded knowledge conflicts (`evolve kb conflicts`).
    KbConflicts,
    /// Summarize query hotspots, gaps, and feedback (`evolve kb analytics`).
    KbAnalytics,
    /// Read-only Wiki freshness, conflict, and anchor audit (`evolve kb lint`).
    KbLint,
    /// Unified knowledge health diagnostics (`evolve kb doctor`).
    KbDoctor,
    /// Read-only Evolve Session inspection (`evolve session get` or `evolve session list`).
    SessionStatus {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<EvolveSessionListStatus>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        query: Option<String>,
    },
    /// Read-only Evolve Run inspection or preflight check (`evolve run get` or `evolve run check`).
    RunStatus {
        session_id: String,
        run_id: String,
        #[serde(default)]
        check: bool,
    },
}

/// Governed mutating `evolve` knowledge operations (episodic memory writes,
/// receipt feedback, closeout/Wiki proposal staging, human-approved publishing,
/// candidate disposition, consolidation, session harvest, and safe init).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum EvolveKnowledgeManageOperation {
    /// Record an episodic working memory (`evolve kb add --kind episodic`).
    AddEpisodic {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        record_type: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        supersedes: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Update an existing episodic working memory (`evolve kb update`).
    UpdateEpisodic {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        record_type: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        supersedes: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Archive/delete a conflicting or invalidated episodic record (`evolve kb delete`).
    ArchiveEpisodic {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        superseded_by: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Record measured knowledge adoption/outcome on an existing `--reads` receipt (`evolve kb feedback`).
    Feedback {
        id: String,
        outcome: EvolveFeedbackOutcome,
        reads_path: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
    },
    /// Stage a new formal Wiki proposal in `closeout.db` without mutating `wiki/entries/` (`evolve kb add --kind reference|constraint`).
    StageWikiAdd {
        text: String,
        kind: EvolveWikiKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        entry_scopes: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        categories: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        promoted_from: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        supersedes: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        closeout_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        candidate_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Stage a formal Wiki update/promotion proposal in `closeout.db` without mutating `wiki/entries/` (`evolve kb update`).
    StageWikiUpdate {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<EvolveWikiKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        entry_scopes: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        categories: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        supersedes: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        closeout_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        candidate_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Stage a formal Wiki retirement proposal in `closeout.db` (`evolve kb delete`).
    StageWikiRetire {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        superseded_by: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Apply one explicitly human-approved staged Wiki change (`evolve kb apply <change-id>`).
    ApplyChange {
        change_id: String,
        confirm_human_approval: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Publish one explicitly human-approved standalone reference candidate (`evolve kb candidates publish`).
    PublishCandidate {
        closeout_id: String,
        candidate_id: String,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        entry: Option<String>,
        confirm_human_approval: bool,
    },
    /// Classify and record candidate route (`evolve kb candidates route`).
    RouteCandidate {
        closeout_id: String,
        candidate_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skill: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skill_version: Option<String>,
    },
    /// Dismiss a reviewed closeout candidate (`evolve kb candidates dismiss`).
    DismissCandidate {
        closeout_id: String,
        candidate_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// Restore a previously dismissed closeout candidate (`evolve kb candidates restore`).
    RestoreCandidate {
        closeout_id: String,
        candidate_id: String,
    },
    /// Fold non-conflicting cold episodic memories into fuzzy summaries (`evolve kb consolidate`).
    Consolidate {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<EvolveConsolidateMode>,
        #[serde(default)]
        dry_run: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<EvolveKnowledgeScope>,
    },
    /// Extract review candidates for one completed Session (`evolve kb harvest session`).
    HarvestSession {
        session_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_project: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        receipt_id: Option<String>,
    },
    /// Safely initialize `wiki/purpose.md`, `wiki/schema.md`, and empty `wiki/entries/` (`evolve kb init`).
    Init,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "surface",
    content = "payload",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum EvolveKnowledgeOperation {
    Read(EvolveKnowledgeReadOperation),
    Manage(EvolveKnowledgeManageOperation),
    /// Internal startup search, restricted to the authorized Project's knowledge.
    Startup {
        query: String,
        only_managed: bool,
    },
    Session {
        session_id: String,
        operation: EvolveSessionOperation,
    },
    Run {
        session_id: String,
        operation: EvolveRunOperation,
    },
}

impl EvolveKnowledgeOperation {
    /// These surfaces require a registration witness and the trusted workflow executor.
    pub fn is_workflow(&self) -> bool {
        self.is_workflow_status()
            || matches!(
                self,
                Self::Startup { .. } | Self::Session { .. } | Self::Run { .. }
            )
    }

    pub fn is_workflow_status(&self) -> bool {
        matches!(
            self,
            Self::Read(
                EvolveKnowledgeReadOperation::SessionStatus { .. }
                    | EvolveKnowledgeReadOperation::RunStatus { .. }
            )
        )
    }

    /// A status lookup does not advance the workflow, but Evolve opens a
    /// writable SQLite connection and may prepare its working directory.
    pub fn requires_project_write(&self) -> bool {
        self.is_mutation() || self.is_workflow_status()
    }

    pub fn session_status(session_id: String) -> Self {
        Self::Read(EvolveKnowledgeReadOperation::SessionStatus {
            session_id: Some(session_id),
            status: None,
            query: None,
        })
    }

    pub fn is_mutation(&self) -> bool {
        match self {
            Self::Read(_) | Self::Startup { .. } => false,
            Self::Manage(EvolveKnowledgeManageOperation::Consolidate { dry_run: true, .. }) => {
                false
            }
            Self::Manage(_) | Self::Session { .. } | Self::Run { .. } => true,
        }
    }

    pub fn writes_formal_wiki(&self) -> bool {
        matches!(
            self,
            Self::Manage(
                EvolveKnowledgeManageOperation::ApplyChange { .. }
                    | EvolveKnowledgeManageOperation::PublishCandidate { .. }
                    | EvolveKnowledgeManageOperation::Init
            )
        )
    }

    pub fn action_name(&self) -> &'static str {
        match self {
            Self::Read(op) => op.action_name(),
            Self::Manage(op) => op.action_name(),
            Self::Startup { .. } => "search_context",
            Self::Session { operation, .. } => operation.action_name(),
            Self::Run { operation, .. } => operation.action_name(),
        }
    }

    pub fn scope_label(&self) -> Option<&'static str> {
        match self {
            Self::Read(op) => op.scope().map(EvolveKnowledgeScope::as_cli_str),
            Self::Manage(op) => op.scope().map(EvolveKnowledgeScope::as_cli_str),
            Self::Startup { .. } | Self::Session { .. } | Self::Run { .. } => Some("project"),
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::Read(op) => op.validate(),
            Self::Manage(op) => op.validate(),
            Self::Startup { query, .. } => validate_positional_text(query, MAX_SHORT_FIELD_CHARS),
            Self::Session {
                session_id,
                operation,
            } => {
                workflow::validate_session(session_id)?;
                operation.validate()
            }
            Self::Run {
                session_id,
                operation,
            } => {
                workflow::validate_session(session_id)?;
                operation.validate()
            }
        }
    }

    /// Build exact CLI argv (excluding the `evolve` binary itself) pinned to the
    /// authoritative project root. Callers MUST invoke `validate()` first.
    pub fn build_cli_args(&self, project_root: &str) -> Vec<String> {
        match self {
            Self::Read(op) => op.build_cli_args(project_root),
            Self::Manage(op) => op.build_cli_args(project_root),
            Self::Startup { query, .. } => [
                "search",
                query.trim(),
                "--root",
                project_root,
                "--mode",
                "context",
                "--from",
                "kb",
                "--scope",
                "project",
                "--limit",
                "5",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            Self::Session {
                session_id,
                operation,
            } => operation.build_cli_args(project_root, session_id),
            Self::Run {
                session_id,
                operation,
            } => operation.build_cli_args(project_root, session_id),
        }
    }
}

impl EvolveKnowledgeReadOperation {
    pub fn action_name(&self) -> &'static str {
        match self {
            Self::SearchContext { .. } => "search_context",
            Self::KbSearch { .. } => "kb_search",
            Self::KbGet { .. } => "kb_get",
            Self::KbList { .. } => "kb_list",
            Self::KbTopics { .. } => "kb_topics",
            Self::KbChanges { .. } => "kb_changes",
            Self::KbCloseouts { .. } => "kb_closeouts",
            Self::KbCandidatesShow { .. } => "kb_candidates_show",
            Self::KbLineage { .. } => "kb_lineage",
            Self::KbConflicts => "kb_conflicts",
            Self::KbAnalytics => "kb_analytics",
            Self::KbLint => "kb_lint",
            Self::KbDoctor => "kb_doctor",
            Self::SessionStatus { .. } => "session_status",
            Self::RunStatus { .. } => "run_status",
        }
    }

    pub fn scope(&self) -> Option<EvolveKnowledgeScope> {
        match self {
            Self::SearchContext { scope, .. }
            | Self::KbSearch { scope, .. }
            | Self::KbGet { scope, .. }
            | Self::KbList { scope, .. }
            | Self::KbTopics { scope }
            | Self::KbChanges { scope, .. } => *scope,
            _ => None,
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::SearchContext {
                query,
                task,
                paths,
                categories,
                session,
                memory_session,
                reads_path,
                limit,
                ..
            } => {
                validate_positional_text(query, MAX_SHORT_FIELD_CHARS)?;
                validate_opt_token(task.as_deref())?;
                validate_token_list(paths)?;
                validate_token_list(categories)?;
                validate_opt_token(session.as_deref())?;
                validate_opt_token(memory_session.as_deref())?;
                validate_opt_relative_path(reads_path.as_deref())?;
                validate_opt_limit(*limit)?;
            }
            Self::KbSearch {
                query,
                within,
                topic,
                tags,
                scene,
                record_type,
                task,
                reads_path,
                limit,
                page,
                ..
            } => {
                validate_positional_text(query, MAX_SHORT_FIELD_CHARS)?;
                validate_opt_token(within.as_deref())?;
                validate_opt_token(topic.as_deref())?;
                validate_token_list(tags)?;
                validate_opt_token(scene.as_deref())?;
                validate_opt_token(record_type.as_deref())?;
                validate_opt_token(task.as_deref())?;
                validate_opt_relative_path(reads_path.as_deref())?;
                validate_opt_limit(*limit)?;
                validate_opt_page(*page)?;
            }
            Self::KbGet {
                ids,
                pick,
                from_search,
                task,
                reads_path,
                ..
            } => {
                if ids.is_empty() && pick.is_none() {
                    return Err("kb_get requires at least one id or pick selector");
                }
                validate_token_list(ids)?;
                validate_opt_token(pick.as_deref())?;
                validate_opt_token(from_search.as_deref())?;
                validate_opt_token(task.as_deref())?;
                validate_opt_relative_path(reads_path.as_deref())?;
            }
            Self::KbList {
                topic,
                categories,
                limit,
                page,
                ..
            } => {
                validate_opt_token(topic.as_deref())?;
                validate_token_list(categories)?;
                validate_opt_limit(*limit)?;
                validate_opt_page(*page)?;
            }
            Self::KbTopics { .. } => {}
            Self::KbChanges { change_id, .. } => {
                validate_opt_token(change_id.as_deref())?;
            }
            Self::KbCloseouts { session_id, .. } => {
                validate_opt_token(session_id.as_deref())?;
            }
            Self::KbCandidatesShow {
                receipt_id,
                source_project,
            } => {
                validate_token(receipt_id)?;
                validate_opt_token(source_project.as_deref())?;
            }
            Self::KbLineage { id } => {
                validate_token(id)?;
            }
            Self::KbConflicts | Self::KbAnalytics | Self::KbLint | Self::KbDoctor => {}
            Self::SessionStatus {
                session_id,
                status,
                query,
            } => {
                if let Some(id) = session_id {
                    workflow::validate_id(id)?;
                }
                if session_id.is_some() && (status.is_some() || query.is_some()) {
                    return Err(
                        "session_status cannot combine session_id with list filters status or query",
                    );
                }
                if let Some(q) = query.as_deref() {
                    validate_positional_text(q, MAX_SHORT_FIELD_CHARS)?;
                }
            }
            Self::RunStatus {
                session_id, run_id, ..
            } => {
                workflow::validate_id(session_id)?;
                workflow::validate_id(run_id)?;
            }
        }
        Ok(())
    }

    pub fn build_cli_args(&self, project_root: &str) -> Vec<String> {
        let mut args = Vec::new();
        match self {
            Self::SearchContext {
                query,
                from,
                scope,
                task,
                paths,
                categories,
                session,
                memory_session,
                reads_path,
                expand_fuzzy,
                limit,
                format,
            } => {
                args.extend([
                    "search".into(),
                    query.trim().into(),
                    "--root".into(),
                    project_root.into(),
                    "--mode".into(),
                    "context".into(),
                ]);
                if let Some(from) = from {
                    args.extend(["--from".into(), from.as_cli_str().into()]);
                }
                push_opt_scope(&mut args, *scope);
                push_opt_flag(&mut args, "--task", task.as_deref());
                push_repeated_flag(&mut args, "--path", paths);
                push_repeated_flag(&mut args, "--category", categories);
                push_opt_flag(&mut args, "--session", session.as_deref());
                push_opt_flag(&mut args, "--memory-session", memory_session.as_deref());
                push_opt_reads(&mut args, project_root, reads_path.as_deref());
                if *expand_fuzzy {
                    args.push("--expand-fuzzy".into());
                }
                push_opt_usize(&mut args, "--limit", *limit);
                push_opt_format(&mut args, *format);
            }
            Self::KbSearch {
                query,
                kind,
                within,
                scope,
                tier,
                topic,
                tags,
                scene,
                record_type,
                task,
                reads_path,
                limit,
                page,
                format,
            } => {
                args.extend([
                    "kb".into(),
                    "search".into(),
                    query.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                if let Some(kind) = kind {
                    args.extend(["--kind".into(), kind.as_cli_str().into()]);
                }
                push_opt_flag(&mut args, "--within", within.as_deref());
                push_opt_scope(&mut args, *scope);
                if let Some(tier) = tier {
                    args.extend(["--tier".into(), tier.as_cli_str().into()]);
                }
                push_opt_flag(&mut args, "--topic", topic.as_deref());
                push_repeated_flag(&mut args, "--tag", tags);
                push_opt_flag(&mut args, "--scene", scene.as_deref());
                push_opt_flag(&mut args, "--type", record_type.as_deref());
                push_opt_flag(&mut args, "--task", task.as_deref());
                push_opt_reads(&mut args, project_root, reads_path.as_deref());
                push_opt_usize(&mut args, "--limit", *limit);
                push_opt_usize(&mut args, "--page", *page);
                push_opt_format(&mut args, *format);
            }
            Self::KbGet {
                ids,
                resolved,
                members,
                history,
                sources,
                lineage,
                pick,
                from_search,
                task,
                scope,
                reads_path,
                format,
            } => {
                args.extend(["kb".into(), "get".into()]);
                for id in ids {
                    args.push(id.trim().into());
                }
                args.extend(["--root".into(), project_root.into()]);
                if *resolved {
                    args.push("--resolved".into());
                }
                if *members {
                    args.push("--members".into());
                }
                if *history {
                    args.push("--history".into());
                }
                if *sources {
                    args.push("--sources".into());
                }
                if *lineage {
                    args.push("--lineage".into());
                }
                push_opt_flag(&mut args, "--pick", pick.as_deref());
                push_opt_flag(&mut args, "--from-search", from_search.as_deref());
                push_opt_flag(&mut args, "--task", task.as_deref());
                push_opt_scope(&mut args, *scope);
                push_opt_reads(&mut args, project_root, reads_path.as_deref());
                push_opt_format(&mut args, *format);
            }
            Self::KbList {
                kind,
                tier,
                topic,
                status,
                scope,
                categories,
                limit,
                page,
                format,
            } => {
                args.extend([
                    "kb".into(),
                    "list".into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                if let Some(kind) = kind {
                    args.extend(["--kind".into(), kind.as_cli_str().into()]);
                }
                if let Some(tier) = tier {
                    args.extend(["--tier".into(), tier.as_cli_str().into()]);
                }
                push_opt_flag(&mut args, "--topic", topic.as_deref());
                if let Some(status) = status {
                    args.extend(["--status".into(), status.as_cli_str().into()]);
                }
                push_opt_scope(&mut args, *scope);
                push_repeated_flag(&mut args, "--category", categories);
                push_opt_usize(&mut args, "--limit", *limit);
                push_opt_usize(&mut args, "--page", *page);
                push_opt_format(&mut args, *format);
            }
            Self::KbTopics { scope } => {
                args.extend([
                    "kb".into(),
                    "topics".into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_scope(&mut args, *scope);
            }
            Self::KbChanges { change_id, scope } => {
                args.extend(["kb".into(), "changes".into()]);
                if let Some(id) = change_id.as_deref() {
                    args.push(id.trim().into());
                }
                args.extend(["--root".into(), project_root.into()]);
                push_opt_scope(&mut args, *scope);
            }
            Self::KbCloseouts { session_id, state } => {
                args.extend(["kb".into(), "closeouts".into()]);
                if let Some(id) = session_id.as_deref() {
                    args.push(id.trim().into());
                }
                args.extend(["--root".into(), project_root.into()]);
                if let Some(state) = state {
                    args.extend(["--state".into(), state.as_cli_str().into()]);
                }
            }
            Self::KbCandidatesShow {
                receipt_id,
                source_project,
            } => {
                args.extend([
                    "kb".into(),
                    "candidates".into(),
                    "show".into(),
                    receipt_id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_flag(&mut args, "--project", source_project.as_deref());
            }
            Self::KbLineage { id } => {
                args.extend([
                    "kb".into(),
                    "lineage".into(),
                    id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
            }
            Self::KbConflicts => {
                args.extend([
                    "kb".into(),
                    "conflicts".into(),
                    "--root".into(),
                    project_root.into(),
                ]);
            }
            Self::KbAnalytics => {
                args.extend([
                    "kb".into(),
                    "analytics".into(),
                    "--root".into(),
                    project_root.into(),
                ]);
            }
            Self::KbLint => {
                args.extend([
                    "kb".into(),
                    "lint".into(),
                    "--root".into(),
                    project_root.into(),
                ]);
            }
            Self::KbDoctor => {
                args.extend([
                    "kb".into(),
                    "doctor".into(),
                    "--root".into(),
                    project_root.into(),
                ]);
            }
            Self::SessionStatus {
                session_id,
                status,
                query,
            } => {
                if let Some(id) = session_id.as_deref() {
                    args.extend([
                        "session".into(),
                        "get".into(),
                        "--session".into(),
                        id.trim().into(),
                        "--root".into(),
                        project_root.into(),
                    ]);
                } else {
                    args.extend([
                        "session".into(),
                        "list".into(),
                        "--root".into(),
                        project_root.into(),
                    ]);
                    if let Some(
                        status @ (EvolveSessionListStatus::Open
                        | EvolveSessionListStatus::Completed),
                    ) = status
                    {
                        args.extend(["--status".into(), status.as_cli_str().into()]);
                    }
                    push_opt_flag(&mut args, "--query", query.as_deref());
                }
            }
            Self::RunStatus {
                session_id,
                run_id,
                check,
            } => {
                args.extend(["run".into(), if *check { "check" } else { "get" }.into()]);
                args.push(run_id.trim().into());
                args.extend([
                    "--session".into(),
                    session_id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
            }
        }
        args
    }
}

impl EvolveKnowledgeManageOperation {
    pub fn action_name(&self) -> &'static str {
        match self {
            Self::AddEpisodic { .. } => "add_episodic",
            Self::UpdateEpisodic { .. } => "update_episodic",
            Self::ArchiveEpisodic { .. } => "archive_episodic",
            Self::Feedback { .. } => "feedback",
            Self::StageWikiAdd { .. } => "stage_wiki_add",
            Self::StageWikiUpdate { .. } => "stage_wiki_update",
            Self::StageWikiRetire { .. } => "stage_wiki_retire",
            Self::ApplyChange { .. } => "apply_change",
            Self::PublishCandidate { .. } => "publish_candidate",
            Self::RouteCandidate { .. } => "route_candidate",
            Self::DismissCandidate { .. } => "dismiss_candidate",
            Self::RestoreCandidate { .. } => "restore_candidate",
            Self::Consolidate { .. } => "consolidate",
            Self::HarvestSession { .. } => "harvest_session",
            Self::Init => "init",
        }
    }

    pub fn scope(&self) -> Option<EvolveKnowledgeScope> {
        match self {
            Self::AddEpisodic { scope, .. }
            | Self::UpdateEpisodic { scope, .. }
            | Self::ArchiveEpisodic { scope, .. }
            | Self::StageWikiAdd { scope, .. }
            | Self::StageWikiUpdate { scope, .. }
            | Self::StageWikiRetire { scope, .. }
            | Self::ApplyChange { scope, .. }
            | Self::Consolidate { scope, .. } => *scope,
            _ => None,
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::AddEpisodic {
                text,
                record_type,
                scene,
                session,
                topic,
                tags,
                evidence,
                supersedes,
                ..
            } => {
                validate_body_text(text)?;
                validate_opt_token(record_type.as_deref())?;
                validate_opt_token(scene.as_deref())?;
                validate_opt_token(session.as_deref())?;
                validate_opt_token(topic.as_deref())?;
                validate_token_list(tags)?;
                validate_token_list(evidence)?;
                validate_token_list(supersedes)?;
            }
            Self::UpdateEpisodic {
                id,
                text,
                record_type,
                scene,
                topic,
                tags,
                evidence,
                supersedes,
                ..
            } => {
                validate_token(id)?;
                if let Some(body) = text.as_deref() {
                    validate_body_text(body)?;
                }
                validate_opt_token(record_type.as_deref())?;
                validate_opt_token(scene.as_deref())?;
                validate_opt_token(topic.as_deref())?;
                validate_token_list(tags)?;
                validate_token_list(evidence)?;
                validate_token_list(supersedes)?;
            }
            Self::ArchiveEpisodic {
                id, superseded_by, ..
            } => {
                validate_token(id)?;
                validate_opt_token(superseded_by.as_deref())?;
            }
            Self::Feedback {
                id,
                reads_path,
                evidence,
                ..
            } => {
                validate_token(id)?;
                validate_relative_path(reads_path)?;
                validate_token_list(evidence)?;
            }
            Self::StageWikiAdd {
                text,
                title,
                entry_scopes,
                categories,
                topic,
                tags,
                evidence,
                promoted_from,
                supersedes,
                closeout_id,
                candidate_id,
                ..
            } => {
                validate_body_text(text)?;
                if let Some(t) = title.as_deref() {
                    validate_positional_text(t, MAX_SHORT_FIELD_CHARS)?;
                }
                validate_token_list(entry_scopes)?;
                validate_token_list(categories)?;
                validate_opt_token(topic.as_deref())?;
                validate_token_list(tags)?;
                validate_token_list(evidence)?;
                validate_token_list(promoted_from)?;
                validate_token_list(supersedes)?;
                validate_opt_token(closeout_id.as_deref())?;
                validate_opt_token(candidate_id.as_deref())?;
            }
            Self::StageWikiUpdate {
                id,
                text,
                title,
                entry_scopes,
                categories,
                tags,
                evidence,
                supersedes,
                closeout_id,
                candidate_id,
                ..
            } => {
                validate_token(id)?;
                if let Some(body) = text.as_deref() {
                    validate_body_text(body)?;
                }
                if let Some(t) = title.as_deref() {
                    validate_positional_text(t, MAX_SHORT_FIELD_CHARS)?;
                }
                validate_token_list(entry_scopes)?;
                validate_token_list(categories)?;
                validate_token_list(tags)?;
                validate_token_list(evidence)?;
                validate_token_list(supersedes)?;
                validate_opt_token(closeout_id.as_deref())?;
                validate_opt_token(candidate_id.as_deref())?;
            }
            Self::StageWikiRetire {
                id,
                superseded_by,
                evidence,
                ..
            } => {
                validate_token(id)?;
                validate_opt_token(superseded_by.as_deref())?;
                validate_token_list(evidence)?;
            }
            Self::ApplyChange {
                change_id,
                confirm_human_approval,
                ..
            } => {
                validate_token(change_id)?;
                if !*confirm_human_approval {
                    return Err(
                        "applying a formal Wiki change requires confirm_human_approval=true after explicit human approval of the fixed change_id",
                    );
                }
            }
            Self::PublishCandidate {
                closeout_id,
                candidate_id,
                title,
                entry,
                confirm_human_approval,
            } => {
                validate_token(closeout_id)?;
                validate_token(candidate_id)?;
                validate_positional_text(title, MAX_SHORT_FIELD_CHARS)?;
                validate_opt_token(entry.as_deref())?;
                if !*confirm_human_approval {
                    return Err(
                        "publishing a formal Wiki candidate requires confirm_human_approval=true after explicit human approval of the fixed candidate_id",
                    );
                }
            }
            Self::RouteCandidate {
                closeout_id,
                candidate_id,
                skill,
                skill_version,
            } => {
                validate_token(closeout_id)?;
                validate_token(candidate_id)?;
                validate_opt_token(skill.as_deref())?;
                validate_opt_token(skill_version.as_deref())?;
            }
            Self::DismissCandidate {
                closeout_id,
                candidate_id,
                reason,
            } => {
                validate_token(closeout_id)?;
                validate_token(candidate_id)?;
                if let Some(r) = reason.as_deref() {
                    validate_positional_text(r, MAX_SHORT_FIELD_CHARS)?;
                }
            }
            Self::RestoreCandidate {
                closeout_id,
                candidate_id,
            } => {
                validate_token(closeout_id)?;
                validate_token(candidate_id)?;
            }
            Self::Consolidate { .. } => {}
            Self::HarvestSession {
                session_id,
                source_project,
                receipt_id,
            } => {
                validate_token(session_id)?;
                validate_opt_token(source_project.as_deref())?;
                validate_opt_token(receipt_id.as_deref())?;
            }
            Self::Init => {}
        }
        Ok(())
    }

    pub fn build_cli_args(&self, project_root: &str) -> Vec<String> {
        let mut args = Vec::new();
        match self {
            Self::AddEpisodic {
                text,
                record_type,
                scene,
                session,
                topic,
                tags,
                evidence,
                supersedes,
                scope,
            } => {
                args.extend([
                    "kb".into(),
                    "add".into(),
                    "--root".into(),
                    project_root.into(),
                    "--kind".into(),
                    "episodic".into(),
                    "--content".into(),
                    text.clone(),
                ]);
                push_opt_flag(&mut args, "--type", record_type.as_deref());
                push_opt_flag(&mut args, "--scene", scene.as_deref());
                push_opt_flag(&mut args, "--session", session.as_deref());
                push_opt_flag(&mut args, "--topic", topic.as_deref());
                push_repeated_flag(&mut args, "--tag", tags);
                push_repeated_flag(&mut args, "--evidence", evidence);
                push_repeated_flag(&mut args, "--supersedes", supersedes);
                push_opt_scope(&mut args, *scope);
            }
            Self::UpdateEpisodic {
                id,
                text,
                record_type,
                scene,
                topic,
                tags,
                evidence,
                supersedes,
                scope,
            } => {
                args.extend([
                    "kb".into(),
                    "update".into(),
                    id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                if let Some(body) = text.as_deref() {
                    args.extend(["--content".into(), body.into()]);
                }
                push_opt_flag(&mut args, "--type", record_type.as_deref());
                push_opt_flag(&mut args, "--scene", scene.as_deref());
                push_opt_flag(&mut args, "--topic", topic.as_deref());
                push_repeated_flag(&mut args, "--tag", tags);
                push_repeated_flag(&mut args, "--evidence", evidence);
                push_repeated_flag(&mut args, "--supersedes", supersedes);
                push_opt_scope(&mut args, *scope);
            }
            Self::ArchiveEpisodic {
                id,
                superseded_by,
                scope,
            } => {
                args.extend([
                    "kb".into(),
                    "delete".into(),
                    id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_flag(&mut args, "--superseded-by", superseded_by.as_deref());
                push_opt_scope(&mut args, *scope);
            }
            Self::Feedback {
                id,
                outcome,
                reads_path,
                evidence,
            } => {
                args.extend([
                    "kb".into(),
                    "feedback".into(),
                    id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                    "--outcome".into(),
                    outcome.as_cli_str().into(),
                ]);
                push_opt_reads(&mut args, project_root, Some(reads_path.as_str()));
                push_repeated_flag(&mut args, "--evidence", evidence);
            }
            Self::StageWikiAdd {
                text,
                kind,
                title,
                entry_scopes,
                categories,
                topic,
                tags,
                evidence,
                promoted_from,
                supersedes,
                closeout_id,
                candidate_id,
                scope,
            } => {
                // Intentionally never passes `--apply`: formal Wiki writes are
                // staged in `.evolve/closeout.db` until explicitly approved.
                args.extend([
                    "kb".into(),
                    "add".into(),
                    "--root".into(),
                    project_root.into(),
                    "--kind".into(),
                    kind.as_cli_str().into(),
                    "--content".into(),
                    text.clone(),
                ]);
                push_opt_flag(&mut args, "--title", title.as_deref());
                push_repeated_flag(&mut args, "--entry-scope", entry_scopes);
                push_repeated_flag(&mut args, "--category", categories);
                push_opt_flag(&mut args, "--topic", topic.as_deref());
                push_repeated_flag(&mut args, "--tag", tags);
                push_repeated_flag(&mut args, "--evidence", evidence);
                push_repeated_flag(&mut args, "--promoted-from", promoted_from);
                push_repeated_flag(&mut args, "--supersedes", supersedes);
                push_opt_flag(&mut args, "--closeout", closeout_id.as_deref());
                push_opt_flag(&mut args, "--candidate", candidate_id.as_deref());
                push_opt_scope(&mut args, *scope);
            }
            Self::StageWikiUpdate {
                id,
                text,
                kind,
                title,
                entry_scopes,
                categories,
                tags,
                evidence,
                supersedes,
                closeout_id,
                candidate_id,
                scope,
            } => {
                // Intentionally never passes `--apply`.
                args.extend([
                    "kb".into(),
                    "update".into(),
                    id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                if let Some(body) = text.as_deref() {
                    args.extend(["--content".into(), body.into()]);
                }
                if let Some(kind) = kind {
                    args.extend(["--kind".into(), kind.as_cli_str().into()]);
                }
                push_opt_flag(&mut args, "--title", title.as_deref());
                push_repeated_flag(&mut args, "--entry-scope", entry_scopes);
                push_repeated_flag(&mut args, "--category", categories);
                push_repeated_flag(&mut args, "--tag", tags);
                push_repeated_flag(&mut args, "--evidence", evidence);
                push_repeated_flag(&mut args, "--supersedes", supersedes);
                push_opt_flag(&mut args, "--closeout", closeout_id.as_deref());
                push_opt_flag(&mut args, "--candidate", candidate_id.as_deref());
                push_opt_scope(&mut args, *scope);
            }
            Self::StageWikiRetire {
                id,
                superseded_by,
                evidence,
                scope,
            } => {
                args.extend([
                    "kb".into(),
                    "delete".into(),
                    id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_flag(&mut args, "--superseded-by", superseded_by.as_deref());
                push_repeated_flag(&mut args, "--evidence", evidence);
                push_opt_scope(&mut args, *scope);
            }
            Self::ApplyChange {
                change_id, scope, ..
            } => {
                args.extend([
                    "kb".into(),
                    "apply".into(),
                    change_id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_scope(&mut args, *scope);
            }
            Self::PublishCandidate {
                closeout_id,
                candidate_id,
                title,
                entry,
                ..
            } => {
                args.extend([
                    "kb".into(),
                    "candidates".into(),
                    "publish".into(),
                    closeout_id.trim().into(),
                    candidate_id.trim().into(),
                    title.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_flag(&mut args, "--entry", entry.as_deref());
            }
            Self::RouteCandidate {
                closeout_id,
                candidate_id,
                skill,
                skill_version,
            } => {
                args.extend([
                    "kb".into(),
                    "candidates".into(),
                    "route".into(),
                    closeout_id.trim().into(),
                    candidate_id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_flag(&mut args, "--skill", skill.as_deref());
                push_opt_flag(&mut args, "--skill-version", skill_version.as_deref());
            }
            Self::DismissCandidate {
                closeout_id,
                candidate_id,
                reason,
            } => {
                args.extend([
                    "kb".into(),
                    "candidates".into(),
                    "dismiss".into(),
                    closeout_id.trim().into(),
                    candidate_id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_flag(&mut args, "--reason", reason.as_deref());
            }
            Self::RestoreCandidate {
                closeout_id,
                candidate_id,
            } => {
                args.extend([
                    "kb".into(),
                    "candidates".into(),
                    "restore".into(),
                    closeout_id.trim().into(),
                    candidate_id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
            }
            Self::Consolidate {
                mode,
                dry_run,
                scope,
            } => {
                args.extend([
                    "kb".into(),
                    "consolidate".into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                if let Some(mode) = mode {
                    args.extend(["--mode".into(), mode.as_cli_str().into()]);
                }
                if *dry_run {
                    args.push("--dry-run".into());
                }
                push_opt_scope(&mut args, *scope);
            }
            Self::HarvestSession {
                session_id,
                source_project,
                receipt_id,
            } => {
                args.extend([
                    "kb".into(),
                    "harvest".into(),
                    "session".into(),
                    session_id.trim().into(),
                    "--root".into(),
                    project_root.into(),
                ]);
                push_opt_flag(&mut args, "--project", source_project.as_deref());
                push_opt_flag(&mut args, "--receipt", receipt_id.as_deref());
            }
            Self::Init => {
                args.extend([
                    "kb".into(),
                    "init".into(),
                    "--root".into(),
                    project_root.into(),
                ]);
            }
        }
        args
    }
}

/// Wire request sent from Control to the Runner holding the authorized Project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvolveKnowledgeRequest {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_project_identity: Option<String>,
    pub operation: EvolveKnowledgeOperation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
}

impl EvolveKnowledgeRequest {
    pub fn effective_timeout_secs(&self) -> u64 {
        self.timeout_secs
            .unwrap_or(EVOLVE_KNOWLEDGE_DEFAULT_TIMEOUT_SECS)
            .clamp(1, EVOLVE_KNOWLEDGE_MAX_TIMEOUT_SECS)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        validate_token(&self.project_id)?;
        match &self.expected_project_identity {
            None if self.operation.is_workflow() => {
                return Err("workflow request requires expected_project_identity")
            }
            Some(identity)
                if identity.len() != 64 || !identity.bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                return Err("expected_project_identity must contain 64 hexadecimal digits");
            }
            _ => {}
        }
        if let Some(timeout) = self.timeout_secs {
            if !(1..=EVOLVE_KNOWLEDGE_MAX_TIMEOUT_SECS).contains(&timeout) {
                return Err("timeout_secs must be between 1 and 120");
            }
        }
        self.operation.validate()
    }
}

/// Typed bounded response from `evolve_knowledge_read` / `evolve_knowledge_manage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EvolveKnowledgeResponse {
    pub ok: bool,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stderr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_kind: Option<String>,
    #[serde(default)]
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_changed: Option<bool>,
}

fn has_disallowed_control(value: &str, allow_newlines: bool) -> bool {
    value.chars().any(|ch| {
        if ch == '\0' || ch == '\u{7f}' {
            return true;
        }
        if allow_newlines && matches!(ch, '\n' | '\r' | '\t') {
            return false;
        }
        ch.is_control()
    })
}

fn validate_token(value: &str) -> Result<(), &'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_SHORT_FIELD_CHARS {
        return Err("identifier or selector field is empty or too long");
    }
    if trimmed.starts_with('-') || has_disallowed_control(trimmed, false) {
        return Err("identifier or selector field contains disallowed characters or leading dash");
    }
    Ok(())
}

fn validate_opt_token(value: Option<&str>) -> Result<(), &'static str> {
    if let Some(v) = value {
        validate_token(v)?;
    }
    Ok(())
}

fn validate_token_list(values: &[String]) -> Result<(), &'static str> {
    if values.len() > MAX_LIST_ITEMS {
        return Err("too many list entries in evolve knowledge request");
    }
    for value in values {
        validate_token(value)?;
    }
    Ok(())
}

fn validate_positional_text(value: &str, max_chars: usize) -> Result<(), &'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max_chars {
        return Err("text field is empty or exceeds maximum length");
    }
    if trimmed.starts_with('-') || has_disallowed_control(trimmed, false) {
        return Err("query/title text cannot start with '-' or contain control characters");
    }
    Ok(())
}

fn validate_body_text(value: &str) -> Result<(), &'static str> {
    if value.trim().is_empty() || value.chars().count() > MAX_TEXT_FIELD_CHARS {
        return Err("knowledge content is empty or exceeds maximum length");
    }
    if has_disallowed_control(value, true) {
        return Err("knowledge content contains disallowed control characters");
    }
    Ok(())
}

/// Restrict `reads_path` to a clean project-relative path without traversal or
/// absolute/drive prefixes so receipt files stay inside the authorized project.
pub fn validate_relative_path(value: &str) -> Result<(), &'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_SHORT_FIELD_CHARS {
        return Err("reads_path is empty or too long");
    }
    if trimmed.starts_with('-')
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || has_disallowed_control(trimmed, false)
    {
        return Err("reads_path must be a safe project-relative path");
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return Err("reads_path cannot use a Windows drive prefix");
    }
    for segment in trimmed.split(['/', '\\']) {
        if segment == ".." {
            return Err("reads_path cannot contain parent directory traversal");
        }
    }
    Ok(())
}

fn validate_opt_relative_path(value: Option<&str>) -> Result<(), &'static str> {
    if let Some(v) = value {
        validate_relative_path(v)?;
    }
    Ok(())
}

fn validate_opt_limit(limit: Option<usize>) -> Result<(), &'static str> {
    if let Some(v) = limit {
        if !(1..=MAX_LIST_LIMIT).contains(&v) {
            return Err("limit must be between 1 and 200");
        }
    }
    Ok(())
}

fn validate_opt_page(page: Option<usize>) -> Result<(), &'static str> {
    if let Some(v) = page {
        if !(1..=MAX_LIST_PAGE).contains(&v) {
            return Err("page must be between 1 and 10000");
        }
    }
    Ok(())
}

fn push_opt_scope(args: &mut Vec<String>, scope: Option<EvolveKnowledgeScope>) {
    if let Some(scope) = scope {
        args.extend(["--scope".into(), scope.as_cli_str().into()]);
    }
}

fn push_opt_format(args: &mut Vec<String>, format: Option<EvolveKnowledgeFormat>) {
    if let Some(format) = format {
        args.extend(["--format".into(), format.as_cli_str().into()]);
    }
}

fn push_opt_flag(args: &mut Vec<String>, flag: &str, value: Option<&str>) {
    if let Some(value) = value {
        args.extend([flag.into(), value.trim().into()]);
    }
}

fn push_repeated_flag(args: &mut Vec<String>, flag: &str, values: &[String]) {
    for value in values {
        args.extend([flag.into(), value.trim().into()]);
    }
}

fn push_opt_usize(args: &mut Vec<String>, flag: &str, value: Option<usize>) {
    if let Some(value) = value {
        args.extend([flag.into(), value.to_string()]);
    }
}

fn push_opt_reads(args: &mut Vec<String>, project_root: &str, reads_path: Option<&str>) {
    if let Some(rel) = reads_path {
        let joined = std::path::Path::new(project_root).join(rel.trim());
        args.extend(["--reads".into(), joined.to_string_lossy().into_owned()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_wiki_never_emits_apply_flag() {
        let op = EvolveKnowledgeOperation::Manage(EvolveKnowledgeManageOperation::StageWikiAdd {
            text: "2026-12-17 webcodex@5baddabd: always pin --root".into(),
            kind: EvolveWikiKind::Constraint,
            title: Some("Pin project root".into()),
            entry_scopes: vec!["project".into()],
            categories: vec!["security".into()],
            topic: None,
            tags: vec!["governance".into()],
            evidence: vec!["run:123".into()],
            promoted_from: vec![],
            supersedes: vec![],
            closeout_id: None,
            candidate_id: None,
            scope: Some(EvolveKnowledgeScope::Project),
        });
        op.validate().unwrap();
        let args = op.build_cli_args("/repo");
        assert!(!args.iter().any(|arg| arg == "--apply"));
        assert!(args.windows(2).any(|w| w == ["--root", "/repo"]));
        assert!(args.windows(2).any(|w| w == ["--kind", "constraint"]));
    }

    #[test]
    fn apply_change_and_publish_candidate_require_human_approval() {
        let unapproved =
            EvolveKnowledgeOperation::Manage(EvolveKnowledgeManageOperation::ApplyChange {
                change_id: "chg_12345678".into(),
                confirm_human_approval: false,
                scope: None,
            });
        assert!(unapproved.validate().is_err());

        let approved =
            EvolveKnowledgeOperation::Manage(EvolveKnowledgeManageOperation::ApplyChange {
                change_id: "chg_12345678".into(),
                confirm_human_approval: true,
                scope: None,
            });
        approved.validate().unwrap();
        assert!(approved.writes_formal_wiki());

        let unapproved_pub =
            EvolveKnowledgeOperation::Manage(EvolveKnowledgeManageOperation::PublishCandidate {
                closeout_id: "cl_1".into(),
                candidate_id: "cand_1".into(),
                title: "Reusable tip".into(),
                entry: None,
                confirm_human_approval: false,
            });
        assert!(unapproved_pub.validate().is_err());
    }

    #[test]
    fn reads_path_rejects_traversal_and_absolute_paths() {
        for bad in [
            "../outside.json",
            "a/../../outside.json",
            "/etc/passwd",
            "\\windows\\system32",
            "C:\\temp\\reads.json",
            "--flag",
        ] {
            assert!(validate_relative_path(bad).is_err(), "{bad}");
        }
        validate_relative_path(".evolve/runs/r1/knowledge-reads.json").unwrap();
    }

    #[test]
    fn search_context_rejects_flag_injection_and_pins_root() {
        let bad = EvolveKnowledgeOperation::Read(EvolveKnowledgeReadOperation::SearchContext {
            query: "--apply".into(),
            from: None,
            scope: None,
            task: None,
            paths: vec![],
            categories: vec![],
            session: None,
            memory_session: None,
            reads_path: None,
            expand_fuzzy: false,
            limit: None,
            format: None,
        });
        assert!(bad.validate().is_err());

        let good = EvolveKnowledgeOperation::Read(EvolveKnowledgeReadOperation::SearchContext {
            query: "auth token".into(),
            from: Some(EvolveSearchFrom::Kb),
            scope: Some(EvolveKnowledgeScope::Local),
            task: Some("bugfix".into()),
            paths: vec![],
            categories: vec![],
            session: Some("sess-1".into()),
            memory_session: None,
            reads_path: Some(".evolve/reads.json".into()),
            expand_fuzzy: false,
            limit: Some(10),
            format: Some(EvolveKnowledgeFormat::Json),
        });
        good.validate().unwrap();
        let args = good.build_cli_args("D:\\project");
        assert_eq!(args[0], "search");
        assert_eq!(args[1], "auth token");
        assert!(args.windows(2).any(|w| w == ["--mode", "context"]));
        assert!(args.windows(2).any(|w| w == ["--root", "D:\\project"]));
    }

    #[test]
    fn consolidate_dry_run_is_not_mutation() {
        let dry = EvolveKnowledgeOperation::Manage(EvolveKnowledgeManageOperation::Consolidate {
            mode: Some(EvolveConsolidateMode::Extractive),
            dry_run: true,
            scope: None,
        });
        assert!(!dry.is_mutation());
        let wet = EvolveKnowledgeOperation::Manage(EvolveKnowledgeManageOperation::Consolidate {
            mode: Some(EvolveConsolidateMode::Auto),
            dry_run: false,
            scope: None,
        });
        assert!(wet.is_mutation());
    }

    #[test]
    fn normalize_external_cli_path_strips_windows_verbatim_prefixes() {
        assert_eq!(
            normalize_external_cli_path(std::path::Path::new(r"\\?\D:\evolve_workflow")),
            r"D:\evolve_workflow"
        );
        assert_eq!(
            normalize_external_cli_path(std::path::Path::new(r"\\?\UNC\srv\share\repo")),
            r"\\srv\share\repo"
        );
        assert_eq!(
            normalize_external_cli_path(std::path::Path::new("/home/dev/repo")),
            "/home/dev/repo"
        );
    }

    #[test]
    fn session_and_run_status_operations_are_pure_reads_and_build_expected_argv() {
        let list_op = EvolveKnowledgeOperation::Read(EvolveKnowledgeReadOperation::SessionStatus {
            session_id: None,
            status: Some(EvolveSessionListStatus::Open),
            query: Some("webcodex".into()),
        });
        list_op.validate().unwrap();
        assert!(!list_op.is_mutation());
        let list_args = list_op.build_cli_args("D:\\repo");
        assert_eq!(
            list_args,
            vec![
                "session", "list", "--root", "D:\\repo", "--status", "open", "--query", "webcodex",
            ]
        );

        let conflict_op =
            EvolveKnowledgeOperation::Read(EvolveKnowledgeReadOperation::SessionStatus {
                session_id: Some("sess-1".into()),
                status: Some(EvolveSessionListStatus::Open),
                query: None,
            });
        assert!(conflict_op.validate().is_err());

        let run_op = EvolveKnowledgeOperation::Read(EvolveKnowledgeReadOperation::RunStatus {
            session_id: "sess-1".into(),
            run_id: "run-002".into(),
            check: true,
        });
        run_op.validate().unwrap();
        assert!(!run_op.is_mutation());
        assert_eq!(
            run_op.build_cli_args("D:\\repo"),
            vec![
                "run",
                "check",
                "run-002",
                "--session",
                "sess-1",
                "--root",
                "D:\\repo"
            ]
        );
    }
}
