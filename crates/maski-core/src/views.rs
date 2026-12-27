//! What the screens show, assembled from the last scan and the stored records.
use crate::agents::{AGENTS, GLOBAL, SHARED};
use crate::deploy::{Deployment, DeploymentState, name_of};
use crate::error::{Error, Result};
use crate::folders::read_live;
use crate::library::Maski;
use crate::lint::Lint;
use crate::model::*;
use crate::risk::RiskLevel;
use crate::scan::{self, Effective, Inventory, LoadState, Placement, PlacementState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReleaseRef {
    pub id: String,
    pub name: String,
    pub digest: String,
    pub status: ReleaseStatus,
    pub created_at: String,
}

/// One distinct content of a skill found on the machine.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Variant {
    pub digest: String,
    /// Known release with this content.
    pub release: Option<ReleaseRef>,
    /// Folders holding it, such as `~/.claude/skills`.
    pub folders: Vec<String>,
    pub places: u32,
    /// Any path with this content, for reading and comparing.
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Flag {
    /// A folder no longer holds what was deployed there.
    Drifted,
    /// A deployed folder is gone.
    Missing,
    /// An agent sees several versions, or it is not documented which one it uses.
    Ambiguous,
    /// Different contents under one name.
    Diverged,
    /// A new version from the source waits to be read.
    Candidate,
    /// A newer ready release exists than the one deployed somewhere.
    Outdated,
    Broken,
    /// The header of a SKILL.md is missing or is not valid YAML, so agents may skip the skill.
    Malformed,
    /// Never recorded in Maski.
    Untracked,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillRow {
    pub name: String,
    pub description: String,
    /// Most common content first.
    pub variants: Vec<Variant>,
    pub places: u32,
    pub releases: u32,
    pub latest: Option<ReleaseRef>,
    /// Agents whose newest verdict on the latest release is a pass.
    pub tested: Vec<String>,
    pub flags: Vec<Flag>,
    pub risk: Option<RiskLevel>,
    pub description_tokens: u32,
    pub body_tokens: u32,
    pub source: Option<String>,
    pub plugin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CellState {
    /// Neither the agent's own folder nor any other folder it reads has the skill.
    Empty,
    /// The agent gets it from a folder that is not its own.
    Inherited,
    Untracked,
    InSync,
    Drifted,
    /// Differs from the deployed version, and the user chose to leave it.
    Ignored,
    Missing,
    Broken,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Cell {
    pub agent: String,
    pub scope: String,
    pub state: CellState,
    /// Where a deployment to this cell would write.
    pub path: String,
    pub effective: Effective,
    /// Content of the agent's own folder.
    pub own_digest: Option<String>,
    pub binding: Option<Binding>,
    pub bound: Option<ReleaseRef>,
    pub newer: Option<ReleaseRef>,
    pub verdict: Option<Verdict>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatrixRow {
    pub scope: String,
    pub name: String,
    pub path: Option<String>,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BoardCell {
    pub agent: String,
    pub state: CellState,
    pub load: LoadState,
    /// Content the agent loads, or the one deployed when the folder is gone.
    pub digest: Option<String>,
    /// Name of the release with that content.
    pub name: Option<String>,
    pub newer: bool,
    pub verdict: Option<Verdict>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BoardRow {
    pub skill: String,
    pub latest: Option<ReleaseRef>,
    pub cells: Vec<BoardCell>,
}

/// Every skill against every agent, for one scope.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Board {
    pub agents: Vec<String>,
    pub rows: Vec<BoardRow>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentLint {
    pub agent: String,
    pub items: Vec<Lint>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillDetail {
    pub row: SkillRow,
    pub releases: Vec<Release>,
    pub placements: Vec<Placement>,
    pub attestations: Vec<Attestation>,
    pub source: Option<Source>,
    pub matrix: Vec<MatrixRow>,
    /// Checks of the latest release, or of the most common content when there is no release.
    pub lints: Vec<AgentLint>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub present: bool,
    pub cli: Option<String>,
    pub cli_found: bool,
    pub global_dir: String,
    /// Reads `~/.agents/skills` as well as its own folder.
    pub reads_shared: bool,
    pub skills: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AttentionEntry {
    pub skill: String,
    pub agent: Option<String>,
    pub scope: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AttentionGroup {
    pub flag: Flag,
    pub entries: Vec<AttentionEntry>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Overview {
    pub skills: u32,
    pub places: u32,
    pub tracked: u32,
    pub attention: Vec<AttentionGroup>,
    pub agents: Vec<AgentInfo>,
    pub recent: Vec<Deployment>,
    /// Deployments that could not be put back automatically.
    pub stuck: Vec<Deployment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DriftAction {
    /// Record the edited content as a new version.
    Adopt,
    /// Leave it, and stop reporting this exact edit.
    Ignore,
    /// Stop managing the folder. Files stay.
    Forget,
}

pub fn reference(r: &Release) -> ReleaseRef {
    ReleaseRef {
        id: r.id.clone(),
        name: name_of(r),
        digest: r.digest.clone(),
        status: r.status,
        created_at: r.created_at.clone(),
    }
}

/// Whether moving from `old` to `new` is an update. Copies found side by side on the machine are
/// numbered by age, but none of them continues another, so none is offered in place of another.
fn replaces(new: &Release, old: &Release, all: &[Release]) -> bool {
    match new.parent {
        Some(_) => ancestors(all, &new.id).contains(&old.id),
        None => new.origin.kind != "folder",
    }
}

/// Everything the views need, read once.
struct Facts {
    inventory: std::sync::Arc<Inventory>,
    releases: HashMap<String, Vec<Release>>,
    attestations: Vec<Attestation>,
    bindings: Vec<Binding>,
    projects: Vec<Project>,
    sources: Vec<Source>,
    /// Agent ids shown as columns: present on this machine and not hidden.
    agents: Vec<&'static str>,
}

impl Facts {
    fn releases(&self, skill: &str) -> &[Release] {
        self.releases.get(skill).map_or(&[], Vec::as_slice)
    }

    /// Releases are sorted newest first.
    fn latest(&self, skill: &str) -> Option<&Release> {
        self.releases(skill).iter().find(|r| r.status == ReleaseStatus::Ready)
    }

    fn verdict(&self, release: &str, agent: &str) -> Option<Verdict> {
        self.attestations.iter().find(|a| a.release == release && a.agent == agent).map(|a| a.verdict)
    }
}

impl Maski {
    fn facts(&self, only: Option<&str>) -> Result<Facts> {
        let inventory = self.inventory()?;
        let settings = self.settings()?;
        let db = self.db();
        let mut releases: HashMap<String, Vec<Release>> = HashMap::new();
        for r in only.map_or_else(|| db.releases(), |s| db.releases_of(s))? {
            releases.entry(r.skill.clone()).or_default().push(r);
        }
        let shown =
            |a: &&crate::agents::Agent| self.env.is_present(a) && !settings.hidden_agents.iter().any(|h| h == a.id);
        Ok(Facts {
            inventory,
            releases,
            attestations: db.attestations()?,
            bindings: db.bindings()?,
            projects: db.projects()?,
            sources: db.sources()?,
            agents: AGENTS.iter().filter(shown).map(|a| a.id).collect(),
        })
    }

    pub fn skills(&self) -> Result<Vec<SkillRow>> {
        let facts = self.facts(None)?;
        let mut by_name: BTreeMap<&str, Vec<&Placement>> = BTreeMap::new();
        for p in &facts.inventory.placements {
            by_name.entry(&p.skill).or_default().push(p);
        }
        for name in facts.releases.keys() {
            by_name.entry(name).or_default();
        }
        Ok(by_name.into_iter().map(|(n, p)| self.row(&facts, n, &p)).collect())
    }

    fn row(&self, facts: &Facts, name: &str, placements: &[&Placement]) -> SkillRow {
        let releases = facts.releases(name);
        let latest = facts.latest(name);
        let mut variants: Vec<Variant> = Vec::new();
        for p in placements {
            let Some(d) = &p.digest else { continue };
            match variants.iter_mut().find(|v| v.digest == *d) {
                Some(v) => {
                    v.places += 1;
                    if !v.folders.contains(&p.folder) {
                        v.folders.push(p.folder.clone());
                    }
                }
                None => variants.push(Variant {
                    digest: d.clone(),
                    release: releases.iter().find(|r| r.digest == *d).map(reference),
                    folders: vec![p.folder.clone()],
                    places: 1,
                    path: p.path.clone(),
                }),
            }
        }
        variants.sort_by_key(|v| std::cmp::Reverse(v.places));
        let bindings: Vec<&Binding> = facts.bindings.iter().filter(|b| b.skill == name).collect();
        let mut flags = HashSet::new();
        for scope in std::iter::once(GLOBAL).chain(facts.projects.iter().map(|p| p.id.as_str())) {
            let touched = placements.iter().any(|p| p.scope == scope) || bindings.iter().any(|b| b.scope == scope);
            if !touched {
                continue;
            }
            for agent in &facts.agents {
                let c = self.cell(facts, name, placements, agent, scope);
                match c.state {
                    CellState::Drifted => flags.insert(Flag::Drifted),
                    CellState::Missing => flags.insert(Flag::Missing),
                    CellState::Broken => flags.insert(Flag::Broken),
                    _ => false,
                };
                if c.newer.is_some() && c.binding.as_ref().is_some_and(|b| !b.held) {
                    flags.insert(Flag::Outdated);
                }
                if matches!(c.effective.state, LoadState::Several | LoadState::Unclear) {
                    flags.insert(Flag::Ambiguous);
                }
            }
        }
        if variants.len() > 1 && bindings.is_empty() {
            // Once versions are assigned on purpose, having several of them is not a problem.
            flags.insert(Flag::Diverged);
        }
        if placements.iter().any(|p| p.md.as_ref().is_some_and(|m| m.problem.is_some())) {
            flags.insert(Flag::Malformed);
        }
        if self.waiting(releases).next().is_some() {
            flags.insert(Flag::Candidate);
        }
        // Something waiting for review does not mean the copy already in use has been recorded.
        let kept = |r: &&Release| r.status != ReleaseStatus::Candidate;
        if !releases.iter().any(|r| kept(&r)) && placements.iter().any(|p| p.agent.is_some() && p.digest.is_some()) {
            flags.insert(Flag::Untracked);
        }
        let mut flags: Vec<Flag> = flags.into_iter().collect();
        flags.sort();
        let md = latest.map(|r| &r.md).or_else(|| {
            let common = variants.first().map(|v| &v.digest);
            placements.iter().find(|p| p.digest.as_ref() == common && p.md.is_some()).and_then(|p| p.md.as_ref())
        });
        SkillRow {
            name: name.into(),
            description: md.map(|m| m.description.clone()).unwrap_or_default(),
            places: placements.len() as u32,
            releases: releases.iter().filter(|r| r.status != ReleaseStatus::Snapshot).count() as u32,
            latest: latest.map(reference),
            tested: latest
                .map(|r| {
                    let pass = |a: &&crate::agents::Agent| facts.verdict(&r.id, a.id) == Some(Verdict::Pass);
                    AGENTS.iter().filter(pass).map(|a| a.id.to_string()).collect()
                })
                .unwrap_or_default(),
            flags,
            risk: latest.map(Release::risk_level),
            description_tokens: md.map_or(0, |m| m.description_tokens),
            body_tokens: md.map_or(0, |m| m.body_tokens),
            source: facts.sources.iter().find(|s| s.skill == name).map(|s| s.url.clone()),
            plugin: placements.iter().find_map(|p| p.plugin.clone()),
            variants,
        }
    }

    /// Candidates nobody has decided on. One already merged into another version is settled.
    fn waiting<'a>(&self, releases: &'a [Release]) -> impl Iterator<Item = &'a Release> {
        releases.iter().filter(move |r| {
            r.status == ReleaseStatus::Candidate
                && !releases.iter().any(|m| m.origin.merged_from.as_ref() == Some(&r.id))
        })
    }

    fn cell(&self, facts: &Facts, skill: &str, placements: &[&Placement], agent: &str, scope: &str) -> Cell {
        let a = scan::agent(agent).expect("column agents come from the contract table");
        let folder = scan::install_folder(a, scope);
        let own = placements.iter().find(|p| p.folder == folder && p.scope == scope);
        let effective = if agent == SHARED {
            Effective {
                agent: agent.into(),
                state: if own.is_some_and(|p| p.digest.is_some()) { LoadState::Loaded } else { LoadState::Absent },
                path: own.map(|p| p.path.clone()),
                folder: own.map(|p| p.folder.clone()),
                from_scope: own.map(|p| p.scope.clone()),
                digest: own.and_then(|p| p.digest.clone()),
                hidden: Vec::new(),
            }
        } else {
            scan::effective(a, scope, placements)
        };
        let binding = facts.bindings.iter().find(|b| b.skill == skill && b.agent == agent && b.scope == scope);
        let state = match (own, binding) {
            (Some(p), _) if p.state != PlacementState::Ok => CellState::Broken,
            (Some(_), None) => CellState::Untracked,
            (Some(p), Some(b)) if p.digest.as_ref() == Some(&b.digest) => CellState::InSync,
            (Some(p), Some(b)) if p.digest.is_some() && p.digest == b.ignored => CellState::Ignored,
            (Some(_), Some(_)) => CellState::Drifted,
            (None, Some(_)) => CellState::Missing,
            (None, None) if effective.state == LoadState::Absent => CellState::Empty,
            (None, None) => CellState::Inherited,
        };
        let releases = facts.releases(skill);
        let bound = binding.and_then(|b| releases.iter().find(|r| r.id == b.release));
        let newer = bound.and_then(|b| facts.latest(skill).filter(|l| l.seq > b.seq && replaces(l, b, releases)));
        // The verdict is about what the agent loads, wherever that comes from.
        let loaded = releases.iter().find(|r| Some(&r.digest) == effective.digest.as_ref());
        let path = scan::folder_dir(&self.env, &facts.projects, folder, scope).map(|d| d.join(skill));
        Cell {
            agent: agent.into(),
            scope: scope.into(),
            state,
            path: path.unwrap_or_default().to_string_lossy().into(),
            own_digest: own.and_then(|p| p.digest.clone()),
            binding: binding.cloned(),
            bound: bound.map(reference),
            newer: newer.map(reference),
            verdict: loaded.and_then(|r| facts.verdict(&r.id, agent)),
            effective,
        }
    }

    fn matrix(&self, facts: &Facts, skill: &str, placements: &[&Placement]) -> Vec<MatrixRow> {
        let global = std::iter::once((GLOBAL.to_string(), GLOBAL.to_string(), None));
        let projects = facts.projects.iter().map(|p| (p.id.clone(), p.name.clone(), Some(p.path.clone())));
        global
            .chain(projects)
            .map(|(scope, name, path)| MatrixRow {
                cells: facts.agents.iter().map(|a| self.cell(facts, skill, placements, a, &scope)).collect(),
                scope,
                name,
                path,
            })
            .collect()
    }

    pub fn board(&self, scope: &str) -> Result<Board> {
        let facts = self.facts(None)?;
        if scope != GLOBAL && !facts.projects.iter().any(|p| p.id == scope) {
            return Err(Error::new("project.notFound", scope));
        }
        let mut by_name: BTreeMap<&str, Vec<&Placement>> = BTreeMap::new();
        for p in facts.inventory.placements.iter().filter(|p| p.plugin.is_none()) {
            by_name.entry(&p.skill).or_default().push(p);
        }
        for name in facts.releases.keys() {
            by_name.entry(name).or_default();
        }
        let rows = by_name.iter().map(|(name, placements)| {
            let cells = facts.agents.iter().map(|a| {
                let c = self.cell(&facts, name, placements, a, scope);
                let digest = c.effective.digest.clone().or_else(|| c.binding.as_ref().map(|b| b.digest.clone()));
                BoardCell {
                    name: facts.releases(name).iter().find(|r| Some(&r.digest) == digest.as_ref()).map(name_of),
                    agent: c.agent,
                    state: c.state,
                    load: c.effective.state,
                    digest,
                    newer: c.newer.is_some() && c.binding.is_some_and(|b| !b.held),
                    verdict: c.verdict,
                }
            });
            BoardRow { skill: (*name).into(), latest: facts.latest(name).map(reference), cells: cells.collect() }
        });
        Ok(Board { rows: rows.collect(), agents: facts.agents.iter().map(|a| (*a).into()).collect() })
    }

    pub fn skill(&self, name: &str) -> Result<SkillDetail> {
        let mut facts = self.facts(Some(name))?;
        let placements: Vec<Placement> =
            facts.inventory.placements.iter().filter(|p| p.skill == name).cloned().collect();
        let refs: Vec<&Placement> = placements.iter().collect();
        let releases = facts.releases(name).to_vec();
        if placements.is_empty() && releases.is_empty() {
            return Err(Error::new("skill.notFound", name));
        }
        let row = self.row(&facts, name, &refs);
        let md = facts.latest(name).map(|r| r.md.clone()).or_else(|| {
            let common = row.variants.first().map(|v| &v.digest);
            placements.iter().find(|p| p.digest.as_ref() == common).and_then(|p| p.md.clone())
        });
        // A plugin prefix is Maski's own notation, not part of the folder name.
        let folder = name.rsplit(':').next().unwrap_or(name);
        let lints = facts
            .agents
            .iter()
            .filter_map(|id| crate::agents::find(id))
            .map(|a| AgentLint {
                agent: a.id.into(),
                items: md.as_ref().map(|m| crate::lint::check(folder, m, a)).unwrap_or_default(),
            })
            .collect();
        let ids: HashSet<&str> = releases.iter().map(|r| r.id.as_str()).collect();
        let attestations = facts.attestations.iter().filter(|a| ids.contains(a.release.as_str())).cloned().collect();
        let source = facts.sources.iter().position(|s| s.skill == name).map(|i| facts.sources.swap_remove(i));
        Ok(SkillDetail {
            matrix: self.matrix(&facts, name, &refs),
            row,
            releases,
            attestations,
            source,
            placements,
            lints,
        })
    }

    pub fn overview(&self) -> Result<Overview> {
        let facts = self.facts(None)?;
        let rows = self.skills()?;
        let mut groups: BTreeMap<Flag, Vec<AttentionEntry>> = BTreeMap::new();
        for r in rows.iter().filter(|r| r.plugin.is_none()) {
            let detail = |f: Flag| match f {
                Flag::Diverged => r.variants.len().to_string(),
                Flag::Candidate => self.waiting(facts.releases(&r.name)).next().map(name_of).unwrap_or_default(),
                Flag::Outdated => r.latest.as_ref().map(|l| l.name.clone()).unwrap_or_default(),
                _ => String::new(),
            };
            // Untracked is the normal state of a fresh machine, not something to fix.
            for f in r.flags.iter().filter(|f| **f != Flag::Untracked) {
                let entry = AttentionEntry { skill: r.name.clone(), agent: None, scope: None, detail: detail(*f) };
                groups.entry(*f).or_default().push(entry);
            }
        }
        let deployments = self.deployments()?;
        let own = |r: &&SkillRow| r.plugin.is_none();
        Ok(Overview {
            skills: rows.iter().filter(own).count() as u32,
            places: rows.iter().filter(own).map(|r| r.places).sum(),
            tracked: rows.iter().filter(own).filter(|r| r.releases > 0).count() as u32,
            attention: groups.into_iter().map(|(flag, entries)| AttentionGroup { flag, entries }).collect(),
            agents: self.agents()?,
            stuck: deployments.iter().filter(|d| d.state == DeploymentState::NeedsAttention).cloned().collect(),
            recent: deployments.into_iter().take(6).collect(),
        })
    }

    pub fn agents(&self) -> Result<Vec<AgentInfo>> {
        let inventory = self.inventory()?;
        Ok(AGENTS
            .iter()
            .map(|a| {
                let folders = if a.id == SHARED { &[a.global_dir][..] } else { a.reads_global };
                let plugins = format!("~/.{}/plugins", a.id);
                let seen: HashSet<&str> = inventory
                    .placements
                    .iter()
                    .filter(|p| p.scope == GLOBAL && p.digest.is_some())
                    .filter(|p| folders.contains(&p.folder.as_str()) || (p.plugin.is_some() && p.folder == plugins))
                    .map(|p| p.skill.as_str())
                    .collect();
                AgentInfo {
                    id: a.id.into(),
                    name: a.name.into(),
                    present: self.env.is_present(a),
                    cli: a.cli.map(Into::into),
                    cli_found: a.cli.is_some_and(|c| crate::process::which(&self.env, c).is_some()),
                    global_dir: a.global_dir.into(),
                    reads_shared: a.reads_global.contains(&"~/.agents/skills"),
                    skills: seen.len() as u32,
                }
            })
            .collect())
    }

    /// Records what is on the machine now as releases. No agent folder is written.
    pub fn adopt(&self, skills: &[String]) -> Result<u32> {
        let inventory = self.rescan()?;
        let mut count = 0;
        for skill in skills {
            let mut found: Vec<&Placement> = inventory
                .placements
                .iter()
                .filter(|p| p.skill == *skill && p.plugin.is_none() && p.digest.is_some())
                .collect();
            // Oldest first, so version numbers follow the order the edits were made in.
            found.sort_by_key(|p| {
                std::fs::metadata(std::path::Path::new(&p.path).join("SKILL.md")).and_then(|m| m.modified()).ok()
            });
            for p in &found {
                let origin = Origin { kind: "folder".into(), path: Some(p.path.clone()), ..Origin::default() };
                let r = self.import_folder(skill, p.path.as_ref(), origin, ReleaseStatus::Ready)?;
                count += 1;
                if let Some(agent) = &p.agent
                    && self.db().binding(skill, agent, &p.scope)?.is_none()
                {
                    self.db().set_binding(&Binding {
                        skill: skill.clone(),
                        agent: agent.clone(),
                        scope: p.scope.clone(),
                        release: r.id,
                        digest: r.digest,
                        held: false,
                        ignored: None,
                    })?;
                }
            }
            let has_source = self.db().sources()?.iter().any(|s| s.skill == *skill);
            if !found.is_empty()
                && !has_source
                && let Some(s) = self.known_source(skill)
            {
                self.db().set_source(&s)?;
            }
        }
        Ok(count)
    }

    pub fn resolve_drift(&self, skill: &str, agent: &str, scope: &str, action: DriftAction, note: &str) -> Result<()> {
        let binding = self.db().binding(skill, agent, scope)?.ok_or_else(|| Error::new("drift.notManaged", skill))?;
        if action == DriftAction::Forget {
            return self.db().delete_binding(skill, agent, scope);
        }
        let projects = self.db().projects()?;
        let path = crate::deploy::target_path(&self.env, &projects, agent, scope, skill)?;
        let digest = read_live(&path).digest.ok_or_else(|| Error::new("drift.nothingThere", skill))?;
        if action == DriftAction::Ignore {
            return self.db().set_binding(&Binding { ignored: Some(digest), ..binding });
        }
        let bundle = crate::bundle::read(&path, crate::bundle::Limits::default(), None)?;
        let origin = Origin { kind: "folder".into(), path: Some(path.to_string_lossy().into()), ..Origin::default() };
        let parent = Some(binding.release.clone());
        let mut r = self.import_bundle(skill, &bundle, origin, ReleaseStatus::Ready, parent)?;
        if !note.trim().is_empty() && r.note.is_empty() {
            r.note = note.trim().into();
            self.db().update_release(&r)?;
        }
        self.db().set_binding(&Binding { release: r.id, digest: r.digest, ignored: None, ..binding })
    }
}
