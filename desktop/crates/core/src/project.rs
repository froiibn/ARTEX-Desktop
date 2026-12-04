//! Native project contracts. A project reuses WorkspaceId; target ownership
//! comes from its Store and admitted task context, never a model-supplied label.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const MODEL_VERSION: u32 = 1;
pub const FORMAT_VERSION: u32 = 3;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetRef {
    pub id: String,
    pub scope_revision: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct ReportFilter {
    #[serde(default)]
    pub batch_ids: Vec<String>,
    pub since: Option<String>,
    pub until: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Mutation {
    AddTarget {
        address: String,
        name: String,
    },
    SetScope {
        target_id: String,
        policy: Value,
    },
    SetInclusion {
        target_id: String,
        inclusion: String,
    },
    ArchiveTarget {
        target_id: String,
        archived: bool,
    },
    CreateConversation {
        title: String,
        agent_key: String,
        profile_id: Option<String>,
        target_ids: Vec<String>,
    },
    SetConversationDefaults {
        conversation_id: String,
        target_ids: Vec<String>,
    },
    SendMessage {
        conversation_id: String,
        mode: String,
        targets: Vec<TargetRef>,
        message: String,
        attachments: Vec<Value>,
    },
    LinkFinding {
        finding_id: String,
        target_id: String,
        evidence: String,
    },
    SetFindingState {
        link_id: String,
        status: Option<String>,
        severity: Option<String>,
        report: Option<String>,
    },
    RetestFinding {
        link_id: String,
        notes: String,
    },
    ResumeReport {
        report_id: String,
    },
    GenerateReport {
        target_id: String,
        filter: ReportFilter,
    },
    Stop {
        target_id: Option<String>,
        batch_id: Option<String>,
        conversation_id: Option<String>,
        force: bool,
    },
}
impl Mutation {
    pub fn name(&self) -> &'static str {
        match self {
            Self::AddTarget { .. } => "project.target.add",
            Self::SetScope { .. } => "project.target.scope",
            Self::SetInclusion { .. } => "project.target.inclusion",
            Self::ArchiveTarget { .. } => "project.target.archive",
            Self::CreateConversation { .. } => "project.conversation.create",
            Self::SetConversationDefaults { .. } => "project.conversation.defaults",
            Self::SendMessage { .. } => "project.message.send",
            Self::LinkFinding { .. } => "project.finding.link",
            Self::SetFindingState { .. } => "project.finding.update",
            Self::RetestFinding { .. } => "project.finding.retest",
            Self::ResumeReport { .. } => "project.report.resume",
            Self::GenerateReport { .. } => "project.report.generate",
            Self::Stop { .. } => "project.stop",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Query {
    Prepare {
        action: Mutation,
    },
    Targets,
    Overview {
        target_id: String,
    },
    Findings {
        target_id: Option<String>,
    },
    Reports {
        target_id: String,
    },
    Report {
        report_id: String,
        section: Option<usize>,
    },
    Executions {
        target_id: Option<String>,
        conversation_id: Option<String>,
    },
    Batch {
        batch_id: String,
    },
}

/// Store-side invariants apply to native commands and imported/restored graphs.
pub(crate) fn validate_snapshot(s: &crate::Snapshot) -> crate::Result<()> {
    use crate::{Error, Result};
    let bad = |message: &str| -> Result<()> { Err(Error::new("INVALID_PARAMS", message)) };
    for target in s.records("analysis_targets") {
        let address = target.data["canonical_address"].as_str().unwrap_or("");
        if address.is_empty() {
            return bad("Target address is empty");
        }
        if target.data["kind"] == "ip"
            && !address
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.to_string() == address)
        {
            return bad("Target IP is not canonical");
        }
        if target.data["kind"] == "domain"
            && (!address.is_ascii()
                || address != address.to_ascii_lowercase()
                || address.parse::<std::net::IpAddr>().is_ok()
                || address.len() > 253
                || address.split('.').any(|label| {
                    label.is_empty()
                        || label.len() > 63
                        || label.starts_with('-')
                        || label.ends_with('-')
                        || !label
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                }))
        {
            return bad("Target domain is not canonical IDNA");
        }
    }
    for batch in s.records("analysis_batches") {
        let ids = batch.data["selected_target_ids"].as_array().unwrap();
        let mut seen = std::collections::BTreeSet::new();
        if ids.is_empty() {
            return bad("Analysis batch has no target");
        }
        for id in ids {
            let id = id.as_str().unwrap();
            if !seen.insert(id)
                || s.get("analysis_targets", id).is_none()
                || batch.data["scope_snapshots"][id]["target_id"] != id
            {
                return bad("Analysis batch target/scope is inconsistent");
            }
        }
    }
    for row in s.records("analysis_task_contexts") {
        let batch = s
            .get("analysis_batches", row.data["batch_id"].as_str().unwrap())
            .ok_or_else(|| Error::new("VERSION_CONFLICT", "Missing analysis batch"))?;
        if !batch.data["selected_target_ids"]
            .as_array()
            .unwrap()
            .contains(&row.data["target_id"])
        {
            return bad("Task target is outside its admitted batch");
        }
        if let Some(parent) = row.data["parent_context_id"]
            .as_str()
            .and_then(|id| s.get("analysis_task_contexts", id))
        {
            if parent.data["target_id"] != row.data["target_id"]
                || parent.data["batch_id"] != row.data["batch_id"]
            {
                return bad("Child task changed its target or batch");
            }
        }
        if row.data["scope_digest"] != digest(&row.data["scope_snapshot"]) {
            return bad("Task scope digest differs");
        }
        if batch.data["scope_snapshots"][row.data["target_id"].as_str().unwrap()]
            != row.data["scope_snapshot"]
        {
            return bad("Task scope differs from admitted batch");
        }
        if !row.data["task_id"].is_null() && row.data["task_id"] != row.data["origin_task_id"] {
            return bad("Task context identity changed");
        }
    }
    for conv in s.records("conversations") {
        for target in conv.data["project_target_defaults"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if s.get("analysis_targets", target.as_str().unwrap())
                .is_none()
            {
                return bad("Conversation default target disappeared");
            }
        }
    }
    for row in s.records("target_reports") {
        if row.data["state"] == "published"
            && (row.data["revision"].is_null()
                || row.data["published_at"].is_null()
                || row.data["markdown"].is_null()
                || row.data["digest"].is_null())
        {
            return bad("Published report is incomplete");
        }
        if row.data["state"] == "published" {
            let body = &row.data["markdown"];
            let actual = if let Some(text) = body["text"].as_str() {
                format!("{:x}", Sha256::digest(text.as_bytes()))
            } else {
                body["blob"]["sha256"].as_str().unwrap_or("").into()
            };
            if row.data["digest"] != actual {
                return bad("Published report digest differs from Markdown");
            }
        }
        if row.data["state"] != "published" && !row.data["revision"].is_null() {
            return bad("Unpublished report cannot consume a revision");
        }
    }
    Ok(())
}
pub(crate) fn validate_transition(
    previous: &crate::Snapshot,
    next: &crate::Snapshot,
) -> crate::Result<()> {
    use crate::{Error, Result};
    let fixed = |collection: &str, keys: &[&str]| -> Result<()> {
        for old in previous.records(collection) {
            if let Some(new) = next.get(collection, &old.header.id) {
                if keys.iter().any(|k| old.data[*k] != new.data[*k]) {
                    return Err(Error::new(
                        "VERSION_CONFLICT",
                        "Immutable project identity/evidence changed",
                    ));
                }
            }
        }
        Ok(())
    };
    fixed(
        "analysis_targets",
        &["kind", "canonical_address", "network_zone"],
    )?;
    fixed(
        "analysis_batches",
        &[
            "selected_target_ids",
            "scope_snapshots",
            "instruction",
            "requested_at",
            "source_snapshot",
        ],
    )?;
    fixed(
        "analysis_task_contexts",
        &[
            "origin_task_id",
            "batch_id",
            "target_id",
            "scope_snapshot",
            "scope_digest",
        ],
    )?;
    fixed(
        "target_observations",
        &[
            "target_id",
            "intended_target_id",
            "kind",
            "payload",
            "evidence",
            "source_snapshot",
            "outcome",
            "actual_scope",
        ],
    )?;
    for old in previous
        .records("target_reports")
        .into_iter()
        .filter(|r| r.data["state"] == "published")
    {
        if next
            .get("target_reports", &old.header.id)
            .is_some_and(|r| r.data != old.data)
        {
            return Err(Error::new(
                "VERSION_CONFLICT",
                "Published reports are immutable",
            ));
        }
    }
    Ok(())
}

/// One shared host/port/path predicate is used at admission and for every
/// redirect. Parsing/credential checks stay in each URL parser boundary.
pub fn permits_url(scope: &Value, scheme: &str, host: &str, port: Option<u16>, path: &str) -> bool {
    if !matches!(scheme, "http" | "https")
        || scope["network_zone"]
            .as_str()
            .is_some_and(|zone| !zone.is_empty())
    {
        return false;
    }
    let host = host
        .trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let allowed = scope["address"].as_str().unwrap_or("");
    let policy = &scope["policy"];
    if !(host == allowed
        || (policy["include_subdomains"] == true
            && scope["kind"] == "domain"
            && host.ends_with(&format!(".{allowed}"))))
    {
        return false;
    }
    if policy["mode"] == "host" {
        return true;
    }
    // Encoded separators have ambiguous server-side normalization. Do not
    // expand a path-limited scope through an escaped slash or backslash.
    let lower = path.to_ascii_lowercase();
    if ["%2f", "%5c", "%00"]
        .iter()
        .any(|part| lower.contains(part))
    {
        return false;
    }
    let base = policy["path"].as_str().unwrap_or("/");
    scheme == policy["scheme"].as_str().unwrap_or("")
        && port.map(u64::from) == policy["port"].as_u64()
        && (path == base
            || path
                .strip_prefix(base.trim_end_matches('/'))
                .is_some_and(|tail| tail.starts_with('/')))
}

/// Canonical object ordering keeps captured scope/report digests stable across
/// builds whose serde_json feature sets use different map implementations.
pub fn digest(value: &Value) -> String {
    fn ordered(value: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let sorted = map
                    .iter()
                    .map(|(key, value)| (key.clone(), ordered(value)))
                    .collect::<std::collections::BTreeMap<_, _>>();
                Value::Object(sorted.into_iter().collect())
            }
            Value::Array(items) => Value::Array(items.iter().map(ordered).collect()),
            other => other.clone(),
        }
    }
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&ordered(value)).expect("JSON value"))
    )
}

/// Context/configuration operations remain in the full run audit, but are not
/// evidence that a particular target was inspected. Custom tools stay unresolved.
pub fn tool_category(name: &str) -> &'static str {
    static SPEC: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    SPEC.get_or_init(|| crate::contracts::read("project-target.v1.schema.json"))["tool_categories"]
        [name]
        .as_str()
        .unwrap_or("analysis")
}

/// A triggered reporter may use its own transcript while still belonging to the
/// original project conversation. Legacy runs have no target context and retain
/// their direct conversation ownership.
pub fn conversation_owns_run(s: &crate::Snapshot, run: &crate::Record, conversation: &str) -> bool {
    run.data["conversation_id"] == conversation
        || run_context(s, run).is_some_and(|ctx| ctx.data["conversation_id"] == conversation)
}

/// Read server-admitted lineage without depending on the domain execution layer.
/// UI status and domain policy must resolve the same immutable task context.
pub fn task_context<'a>(s: &'a crate::Snapshot, task: &str) -> Option<&'a crate::Record> {
    s.records("analysis_task_contexts")
        .into_iter()
        .find(|r| r.data["task_id"] == task)
}
pub fn run_context<'a>(s: &'a crate::Snapshot, run: &crate::Record) -> Option<&'a crate::Record> {
    run.data["task_id"]
        .as_str()
        .and_then(|id| task_context(s, id))
}
