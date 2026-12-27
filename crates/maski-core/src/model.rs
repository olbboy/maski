//! Records that cross the API. Field names are camelCase on the wire; types are exported to TypeScript.
use crate::bundle::{BundleFile, BundleIssue};
use crate::risk::{RiskLevel, RiskReport};
use crate::skillmd::SkillMd;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReleaseStatus {
    /// Came from outside and has not been read by the user. Never deployable.
    Candidate,
    Ready,
    Rejected,
    /// Kept automatically because a deployment was about to replace it.
    Snapshot,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, optional_fields)]
pub struct Origin {
    /// `folder`, `git`, `merge`, `lock` or `kept`.
    pub kind: String,
    pub path: Option<String>,
    pub url: Option<String>,
    pub subdir: Option<String>,
    pub reference: Option<String>,
    pub commit: Option<String>,
    /// Second parent of a merge.
    pub merged_from: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Release {
    pub id: String,
    pub skill: String,
    pub seq: u32,
    pub label: Option<String>,
    pub digest: String,
    pub parent: Option<String>,
    pub origin: Origin,
    /// Why this version exists, in the user's words.
    pub note: String,
    pub status: ReleaseStatus,
    #[ts(type = "number")]
    pub bytes: u64,
    pub files: Vec<BundleFile>,
    pub issues: Vec<BundleIssue>,
    pub md: SkillMd,
    pub risk: RiskReport,
    /// Set by the user. Can only be above the computed level.
    pub raised: Option<RiskLevel>,
    pub created_at: String,
}

impl Release {
    pub fn risk_level(&self) -> RiskLevel {
        self.raised.map_or(self.risk.level, |r| r.max(self.risk.level))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Verdict {
    Pass,
    Fail,
}

/// Numbers taken from an eval tool's own result file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Evidence {
    pub format: String,
    pub file_name: String,
    /// Digest of the raw file, kept in the object store.
    pub sha256: String,
    pub cases: u32,
    pub runs: u32,
    pub pass_rate: Option<f64>,
    pub pass_rate_without: Option<f64>,
    pub score: Option<f64>,
    pub score_without: Option<f64>,
    pub cost_usd: Option<f64>,
    pub tokens: Option<f64>,
    pub seconds: Option<f64>,
    pub model: Option<String>,
    pub started_at: Option<String>,
    /// Things a reader should doubt, as codes.
    pub caveats: Vec<String>,
    pub failed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Attestation {
    pub id: String,
    pub release: String,
    pub agent: String,
    pub agent_version: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub verdict: Verdict,
    pub note: String,
    pub evidence: Option<Evidence>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    pub exists: bool,
}

/// The release a folder is supposed to hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Binding {
    pub skill: String,
    pub agent: String,
    pub scope: String,
    pub release: String,
    pub digest: String,
    /// Skipped by bulk updates, set after a rollback so a bad version is not pushed again.
    pub held: bool,
    /// Digest of a local edit the user chose to live with.
    pub ignored: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Source {
    pub skill: String,
    pub url: String,
    pub subdir: String,
    /// `None` follows the remote's default branch.
    pub reference: Option<String>,
    pub commit: Option<String>,
    pub checked_at: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillSet {
    pub name: String,
    pub skills: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Gate {
    /// Deploying without a passing test for that agent needs a typed reason.
    Strict,
    /// Missing tests are shown but do not stop anything.
    Relaxed,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    pub gate: Gate,
    /// Agents hidden from the matrix even though their folder exists.
    pub hidden_agents: Vec<String>,
    /// Reading Claude Code transcripts to count skill calls is opt-in.
    pub read_usage: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { gate: Gate::Strict, hidden_agents: Vec::new(), read_usage: false }
    }
}

pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .expect("zero is a valid nanosecond")
        .format(&time::format_description::well_known::Rfc3339)
        .expect("UTC formats as RFC 3339")
}

pub fn new_id() -> String {
    uuid::Uuid::now_v7().simple().to_string()
}

/// A release and everything it was made from, following edits, updates and merges.
pub(crate) fn ancestors(all: &[Release], start: &str) -> std::collections::HashSet<String> {
    let (mut seen, mut queue) = (std::collections::HashSet::new(), vec![start.to_string()]);
    while let Some(id) = queue.pop() {
        if let Some(r) = all.iter().find(|r| r.id == id).filter(|_| seen.insert(id.clone())) {
            queue.extend(r.parent.iter().chain(&r.origin.merged_from).cloned());
        }
    }
    seen
}
