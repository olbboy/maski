//! `maski.lock.json`: which version each agent uses in a project, to commit next to the code.
use crate::deploy::{Change, name_of};
use crate::error::{At, Error, Result};
use crate::library::Maski;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ts_rs::TS;

pub const FILE: &str = "maski.lock.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lock {
    version: u32,
    skills: BTreeMap<String, LockedSkill>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct LockedSkill {
    /// Agent id to digest.
    agents: BTreeMap<String, String>,
    releases: BTreeMap<String, LockedRelease>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct LockedRelease {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<LockedSource>,
    /// Passing tests, so a teammate can see what the choice was based on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tested: Vec<LockedTest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LockedSource {
    url: String,
    subdir: String,
    commit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LockedTest {
    agent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    date: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LockImport {
    /// Places that differ from the lock file, ready to be planned.
    pub changes: Vec<Change>,
    /// Fetched just now and waiting to be read before they can be deployed.
    pub to_review: Vec<String>,
    /// `skill (reason code)` for versions that could not be obtained.
    pub missing: Vec<LockMissing>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LockMissing {
    pub skill: String,
    pub agent: String,
    pub reason: String,
}

impl Maski {
    fn lock_path(&self, project: &str) -> Result<PathBuf> {
        let p = self.db().projects()?.into_iter().find(|p| p.id == project);
        Ok(Path::new(&p.ok_or_else(|| Error::new("project.notFound", project))?.path).join(FILE))
    }

    pub fn export_lock(&self, project: &str) -> Result<String> {
        let path = self.lock_path(project)?;
        let mut lock = Lock { version: 1, skills: BTreeMap::new() };
        let (bindings, attestations) = (self.db().bindings()?, self.db().attestations()?);
        for b in bindings.into_iter().filter(|b| b.scope == project) {
            let r = self.db().release(&b.release)?;
            let tested = attestations
                .iter()
                .filter(|a| a.release == r.id && a.verdict == Verdict::Pass)
                .map(|a| LockedTest {
                    agent: a.agent.clone(),
                    agent_version: a.agent_version.clone(),
                    model: a.model.clone(),
                    date: a.created_at.clone(),
                })
                .collect();
            let source = match (&r.origin.url, &r.origin.commit) {
                (Some(url), Some(commit)) => Some(LockedSource {
                    url: url.clone(),
                    subdir: r.origin.subdir.clone().unwrap_or_default(),
                    commit: commit.clone(),
                }),
                _ => None,
            };
            let entry = lock.skills.entry(b.skill).or_default();
            entry.agents.insert(b.agent, r.digest.clone());
            entry.releases.insert(r.digest.clone(), LockedRelease { name: name_of(&r), source, tested });
        }
        if lock.skills.is_empty() {
            return Err(Error::new("lock.nothingDeployed", project));
        }
        let text = serde_json::to_string_pretty(&lock)? + "\n";
        let tmp = path.with_extension(format!("tmp-{}", new_id()));
        crate::objects::write_synced(&tmp, text.as_bytes())?;
        std::fs::rename(&tmp, &path).at(&path)?;
        Ok(path.to_string_lossy().into())
    }

    /// Turns a lock file into changes to plan. Content is matched by digest, never by name.
    pub fn import_lock(&self, project: &str) -> Result<LockImport> {
        let path = self.lock_path(project)?;
        let lock: Lock = serde_json::from_slice(&std::fs::read(&path).at(&path)?)
            .map_err(|e| Error::new("lock.notReadable", e.to_string()))?;
        if lock.version != 1 {
            return Err(Error::new("lock.newerVersion", lock.version.to_string()));
        }
        let mut out = LockImport { changes: Vec::new(), to_review: Vec::new(), missing: Vec::new() };
        for (skill, entry) in lock.skills {
            crate::library::check_skill_name(&skill)?;
            for (agent, digest) in &entry.agents {
                crate::scan::agent(agent)?;
                let known = self.db().release_by_digest(&skill, digest)?;
                let found = match known {
                    Some(r) => Ok(r),
                    None => self.fetch_locked(&skill, digest, entry.releases.get(digest)),
                };
                match found {
                    Ok(r) => {
                        if r.status == ReleaseStatus::Candidate && !out.to_review.contains(&skill) {
                            out.to_review.push(skill.clone());
                        }
                        out.changes.push(Change {
                            skill: skill.clone(),
                            agent: agent.clone(),
                            scope: project.into(),
                            release: Some(r.id),
                        });
                    }
                    Err(e) => out.missing.push(LockMissing {
                        skill: skill.clone(),
                        agent: agent.clone(),
                        reason: e.code.into(),
                    }),
                }
            }
        }
        // Places that already hold the locked version need no deployment.
        if !out.changes.is_empty() {
            let plan = self.plan(&out.changes)?;
            let (same, differ): (Vec<_>, Vec<_>) = plan.items.into_iter().partition(|i| i.unchanged);
            out.changes = differ.into_iter().map(|i| i.change).collect();
            // They are recorded all the same, or the next export would drop them from the shared file.
            for i in same.iter().filter(|i| !out.to_review.contains(&i.change.skill)) {
                self.record_in_place(i)?;
            }
        }
        Ok(out)
    }

    fn fetch_locked(&self, skill: &str, digest: &str, r: Option<&LockedRelease>) -> Result<Release> {
        let s = r.and_then(|r| r.source.as_ref()).ok_or_else(|| Error::new("lock.noSource", skill))?;
        self.import_exact(skill, &s.url, &s.subdir, &s.commit, digest)
    }
}
