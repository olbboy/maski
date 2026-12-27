//! Guarded deployment: plan without writing, then apply as one journaled transaction.
//!
//! Every folder is replaced by renames on its own volume. The journal is written before each step,
//! so an interrupted run is undone on the next launch.
use crate::agents::{Env, GLOBAL, SHARED};
use crate::bundle::{self, Limits, hash_bytes};
use crate::error::{At, Error, Result};
use crate::folders::{
    self, clean_scratch, copy_tree, count_changes, holds, needs_original, read_live, real_path, rename, scratch_dir,
    sync_dir,
};
use crate::journal::state_text;
use crate::library::{Maski, simplify};
use crate::lint::LintLevel;
use crate::model::*;
use crate::risk;
use crate::scan::{self, LoadState, Placement, PlacementState};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Change {
    pub skill: String,
    pub agent: String,
    /// `global` or a project id.
    pub scope: String,
    /// `None` removes the skill from that folder.
    pub release: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Severity {
    /// Cannot be deployed at all.
    Block,
    /// Needs a typed reason, which is kept in the history.
    Confirm,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Notice {
    pub code: String,
    pub severity: Severity,
    pub params: Vec<String>,
}

fn notice(code: &str, severity: Severity, params: &[&str]) -> Notice {
    Notice { code: code.into(), severity, params: params.iter().map(ToString::to_string).collect() }
}

/// What a target folder holds, precisely enough to put it back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Held {
    pub digest: Option<String>,
    pub release: Option<String>,
    pub label: Option<String>,
    /// Target when the folder itself was a symlink.
    pub link: Option<String>,
    /// Original kept aside because it holds things a release does not record.
    pub kept_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanItem {
    pub change: Change,
    pub path: String,
    pub scope_name: String,
    pub before: Held,
    pub after: Held,
    pub added: u32,
    pub modified: u32,
    pub removed: u32,
    /// Other agents that read the same folder and will see the change too.
    pub also_reaches: Vec<String>,
    pub notices: Vec<Notice>,
    /// Nothing to do: the folder already holds this content.
    pub unchanged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Plan {
    /// Applying requires this exact value, so what was reviewed is what runs.
    pub token: String,
    pub items: Vec<PlanItem>,
    pub needs_reason: bool,
    pub blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DeploymentState {
    Running,
    Done,
    /// Something failed and every folder was put back.
    Reversed,
    /// Putting folders back failed too. The kept copies are listed.
    NeedsAttention,
    /// Was in need of attention until the user dealt with the folders by hand.
    Settled,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeploymentItem {
    pub change: Change,
    pub path: String,
    pub scope_name: String,
    pub before: Held,
    pub after: Held,
    /// Binding that was in force before, restored on rollback.
    pub binding: Option<Binding>,
    /// Scratch folder next to the target, on the same volume.
    pub scratch: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Deployment {
    pub id: String,
    /// `deploy` or `rollback`.
    pub kind: String,
    pub state: DeploymentState,
    pub reason: Option<String>,
    pub undoes: Option<String>,
    pub undone_by: Option<String>,
    pub created_at: String,
    pub items: Vec<DeploymentItem>,
}

/// Scratch entries, in the order they appear.
const STAGED: &str = "next";
const BACKUP: &str = "previous";
const UNDONE: &str = "undone";

struct Prepared {
    plan: Plan,
    releases: Vec<Option<Release>>,
}

impl Maski {
    /// Works out what a set of changes would do. Writes nothing.
    pub fn plan(&self, changes: &[Change]) -> Result<Plan> {
        Ok(self.prepare(changes)?.plan)
    }

    fn prepare(&self, changes: &[Change]) -> Result<Prepared> {
        if changes.is_empty() {
            return Err(Error::new("plan.empty", ""));
        }
        let inventory = self.inventory()?;
        let settings = self.settings()?;
        let db = self.db();
        let projects = db.projects()?;
        let attestations = db.attestations()?;
        let mut items: Vec<PlanItem> = Vec::new();
        let mut releases = Vec::new();
        let mut places = Vec::new();
        for c in changes {
            crate::library::check_skill_name(&c.skill)?;
            let agent = scan::agent(&c.agent)?;
            let folder = scan::install_folder(agent, &c.scope);
            let root = scan::folder_dir(&self.env, &projects, folder, &c.scope)
                .ok_or_else(|| Error::new("project.notFound", &c.scope))?;
            let project = projects.iter().find(|p| p.id == c.scope);
            let path = root.join(&c.skill);
            let shown = path.to_string_lossy().to_string();
            let mut notices = Vec::new();
            if project.is_some_and(|p| !p.exists) {
                notices.push(notice("projectMissing", Severity::Block, &[]));
            }
            // Two agents can reach the same folder through a link.
            let real = real_path(&root);
            let place = real.join(&c.skill).to_string_lossy().to_lowercase();
            if places.contains(&place) {
                notices.push(notice("sameFolderTwice", Severity::Block, &[]));
            }
            places.push(place);
            if let Some(p) = project.filter(|p| p.exists)
                && !real.starts_with(real_path(Path::new(&p.path)))
            {
                notices.push(notice("outsideProject", Severity::Confirm, &[&simplify(&real)]));
            }
            let live = read_live(&path);
            let known = match &live.digest {
                Some(d) => db.release_by_digest(&c.skill, d)?,
                None => None,
            };
            let binding = db.binding(&c.skill, agent.id, &c.scope)?;
            let before = Held {
                digest: live.digest.clone(),
                release: known.as_ref().map(|r| r.id.clone()),
                label: known.as_ref().map(name_of),
                link: live.link.clone(),
                kept_at: None,
            };
            match live.problem {
                Some("tooLarge") => notices.push(notice("liveTooLarge", Severity::Block, &[])),
                Some(_) => notices.push(notice("liveUnreadable", Severity::Block, &[])),
                None => {}
            }
            let files = known.as_ref().map_or(&live.files, |r| &r.files);
            if live.digest.is_some() && live.link.is_none() && needs_original(&path, files) {
                notices.push(notice("keepsOriginalAside", Severity::Info, &[]));
            }
            if let Some(b) = &binding
                && live.digest.is_some()
                && live.digest.as_ref() != Some(&b.digest)
            {
                notices.push(notice("localEdits", Severity::Confirm, &[]));
            } else if live.digest.is_some() && known.is_none() {
                notices.push(notice("keepsUnknownVersion", Severity::Info, &[]));
            }
            if let Some(l) = &live.link {
                notices.push(notice("replacesLink", Severity::Info, &[l]));
            }
            let release = c.release.as_deref().map(|id| db.release(id)).transpose()?;
            let mut after = Held::default();
            let mut counts = (0, 0, live.files.len() as u32);
            if let Some(r) = &release {
                if r.skill != c.skill {
                    return Err(Error::new("plan.wrongSkill", &r.id));
                }
                after = Held {
                    digest: Some(r.digest.clone()),
                    release: Some(r.id.clone()),
                    label: Some(name_of(r)),
                    ..Held::default()
                };
                counts = count_changes(&live.files, &r.files);
                match r.status {
                    ReleaseStatus::Candidate => notices.push(notice("notReviewed", Severity::Block, &[])),
                    ReleaseStatus::Rejected => notices.push(notice("rejected", Severity::Block, &[])),
                    ReleaseStatus::Ready | ReleaseStatus::Snapshot => {}
                }
                self.check_release(r, agent.id, &c.scope, known.as_ref(), &attestations, settings.gate, &mut notices);
                // Would the agent really load this copy once it is in place?
                if agent.id != SHARED {
                    let mut after_list: Vec<Placement> = inventory
                        .placements
                        .iter()
                        .filter(|p| p.skill == c.skill && !(p.folder == folder && p.scope == c.scope))
                        .cloned()
                        .collect();
                    after_list.push(planned(c, folder, &shown, &r.digest));
                    let e = scan::effective(agent, &c.scope, &after_list.iter().collect::<Vec<_>>());
                    let elsewhere = e.path.as_deref().unwrap_or_default();
                    match e.state {
                        LoadState::Loaded if e.digest.as_ref() == Some(&r.digest) => {}
                        LoadState::Several => {
                            notices.push(notice("agentSeesSeveral", Severity::Confirm, &[&e.hidden.join(", ")]))
                        }
                        LoadState::Unclear => {
                            notices.push(notice("winnerUnclear", Severity::Confirm, &[&e.hidden.join(", ")]))
                        }
                        _ => notices.push(notice("shadowedBy", Severity::Confirm, &[elsewhere])),
                    }
                }
            } else if live.digest.is_none() && live.link.is_none() {
                notices.push(notice("nothingToRemove", Severity::Info, &[]));
            }
            // Turning a link into a real folder is a change even when the content is the same.
            let unchanged = after.digest == before.digest && live.link.is_none();
            let also_reaches = if unchanged {
                Vec::new()
            } else {
                scan::readers(folder, &c.scope)
                    .iter()
                    .filter(|a| a.id != agent.id && self.env.is_present(a))
                    .map(|a| a.id.to_string())
                    .collect()
            };
            items.push(PlanItem {
                change: c.clone(),
                path: shown,
                scope_name: project.map_or_else(|| GLOBAL.to_string(), |p| p.name.clone()),
                before,
                after,
                added: counts.0,
                modified: counts.1,
                removed: counts.2,
                also_reaches,
                notices,
                unchanged,
            });
            releases.push(release);
        }
        let has =
            |s: Severity| items.iter().filter(|i| !i.unchanged).any(|i| i.notices.iter().any(|n| n.severity == s));
        let plan = Plan {
            token: hash_bytes(serde_json::to_string(&items)?.as_bytes()),
            needs_reason: has(Severity::Confirm),
            blocked: has(Severity::Block),
            items,
        };
        Ok(Prepared { plan, releases })
    }

    #[allow(clippy::too_many_arguments)]
    fn check_release(
        &self,
        r: &Release,
        agent: &str,
        scope: &str,
        live: Option<&Release>,
        attestations: &[Attestation],
        gate: Gate,
        out: &mut Vec<Notice>,
    ) {
        let soft = if gate == Gate::Strict { Severity::Confirm } else { Severity::Info };
        // For the shared folder, every agent that reads it is a target.
        let folder = scan::install_folder(scan::agent(agent).expect("checked by the caller"), scope);
        let targets: Vec<&str> = if agent == SHARED {
            let present = |a: &&'static crate::agents::Agent| self.env.is_present(a);
            scan::readers(folder, scope).into_iter().filter(present).map(|a| a.id).collect()
        } else {
            vec![agent]
        };
        let mut untested = Vec::new();
        for t in targets {
            // Attestations are ordered newest first, so the latest verdict is the one that counts.
            match attestations.iter().find(|a| a.release == r.id && a.agent == t).map(|a| a.verdict) {
                Some(Verdict::Pass) => {}
                Some(Verdict::Fail) => out.push(notice("testFailed", Severity::Confirm, &[t])),
                None => untested.push(t),
            }
        }
        if !untested.is_empty() {
            out.push(notice("notTested", soft, &untested));
        }
        for l in self.lints(r, agent).iter().filter(|l| l.level == LintLevel::Error) {
            out.push(notice("willNotLoad", Severity::Confirm, &[&l.code]));
        }
        if let Some(old) = live {
            let new = risk::added_rules(&old.risk, &r.risk);
            if !new.is_empty() {
                out.push(notice(
                    "newAbilities",
                    Severity::Confirm,
                    &new.iter().map(String::as_str).collect::<Vec<_>>(),
                ));
            }
        } else if r.risk_level() == risk::RiskLevel::High {
            out.push(notice("highRisk", Severity::Confirm, &[]));
        }
        let names: Vec<&str> = r
            .issues
            .iter()
            .filter(|i| matches!(i.code.as_str(), "windowsName" | "caseCollision"))
            .map(|i| i.path.as_str())
            .collect();
        if !names.is_empty() {
            out.push(notice("namesNotPortable", if cfg!(windows) { Severity::Block } else { Severity::Info }, &names));
        }
    }

    /// Applies a reviewed plan. Fails without touching anything if the machine has changed since.
    pub fn deploy(&self, changes: &[Change], token: &str, reason: Option<&str>) -> Result<Deployment> {
        let _lock = self.lock()?;
        self.forget_inventory();
        let Prepared { plan, releases } = self.prepare(changes)?;
        if plan.token != token {
            return Err(Error::new("plan.stale", ""));
        }
        if plan.blocked {
            return Err(Error::new("plan.blocked", ""));
        }
        let reason = reason.map(str::trim).filter(|r| !r.is_empty());
        if plan.needs_reason && reason.is_none() {
            return Err(Error::new("plan.needsReason", ""));
        }
        let mut work = Vec::new();
        for (item, release) in plan.items.into_iter().zip(releases) {
            if !item.unchanged {
                work.push((item.change, item.path, item.scope_name, item.before, release));
            } else if let Some(r) = release {
                debug_assert_eq!(Some(&r.id), item.after.release.as_ref());
                self.record_in_place(&item)?;
            }
        }
        if work.is_empty() {
            self.forget_inventory();
            return Err(Error::new("plan.nothingToDo", ""));
        }
        self.run("deploy", reason, None, work)
    }

    /// The folder already holds this version: only the record of what belongs there changes.
    pub(crate) fn record_in_place(&self, i: &PlanItem) -> Result<()> {
        match i.after.release.as_ref().zip(i.after.digest.as_ref()) {
            Some((release, digest)) => self.db().set_binding(&bound(&i.change, release, digest)),
            None => Ok(()),
        }
    }

    /// Puts back what a deployment replaced, unless a folder has changed since.
    pub fn rollback(&self, id: &str, reason: Option<&str>) -> Result<Deployment> {
        let _lock = self.lock()?;
        let target = self.deployment(id)?;
        if target.state != DeploymentState::Done {
            return Err(Error::new("rollback.notDone", id));
        }
        if target.undone_by.is_some() {
            return Err(Error::new("rollback.alreadyUndone", id));
        }
        let mut work = Vec::new();
        for i in &target.items {
            let live = read_live(Path::new(&i.path));
            if !holds(&live, &i.after) {
                return Err(Error::new("rollback.changedSince", &i.path));
            }
            let release = i.before.release.as_deref().map(|r| self.db().release(r)).transpose()?;
            let change = Change { release: i.before.release.clone(), ..i.change.clone() };
            work.push((change, i.path.clone(), i.scope_name.clone(), i.after.clone(), release));
        }
        self.run("rollback", reason, Some(&target), work)
    }

    fn run(
        &self,
        kind: &str,
        reason: Option<&str>,
        undoes: Option<&Deployment>,
        work: Vec<(Change, String, String, Held, Option<Release>)>,
    ) -> Result<Deployment> {
        let id = new_id();
        let mut items = Vec::new();
        for (n, (change, path, scope_name, mut before, release)) in work.into_iter().enumerate() {
            let target = PathBuf::from(&path);
            // Content that no release records yet is stored first, so replacing it never loses it.
            if before.digest.is_some() && before.release.is_none() {
                let origin = Origin { kind: "kept".into(), path: Some(path.clone()), ..Origin::default() };
                let kept = self.import_folder(&change.skill, &target, origin, ReleaseStatus::Snapshot)?;
                if Some(&kept.digest) != before.digest.as_ref() {
                    return Err(Error::new("plan.stale", path));
                }
                before.label = Some(name_of(&kept));
                before.release = Some(kept.id);
            }
            let back = undoes.map(|d| &d.items[n].before);
            let after = Held {
                digest: release.as_ref().map(|r| r.digest.clone()),
                label: release.as_ref().map(name_of),
                release: release.as_ref().map(|r| r.id.clone()),
                link: back.and_then(|b| b.link.clone()),
                kept_at: None,
            };
            let scratch = scratch_dir(&target, &id, n)?;
            let binding = self.db().binding(&change.skill, &change.agent, &change.scope)?;
            items.push(DeploymentItem {
                change,
                path,
                scope_name,
                before,
                after,
                binding,
                scratch: scratch.to_string_lossy().into(),
            });
        }
        self.journal_open(&id, kind, reason, undoes.map(|d| d.id.as_str()), &items)?;
        let result = self.apply(&id, &mut items, undoes);
        self.forget_inventory();
        if let Err(e) = result {
            let state = self.reverse(&id, &items);
            self.journal_state(&id, state)?;
            return Err(if state == DeploymentState::Reversed { e } else { Error::new("deploy.needsAttention", id) });
        }
        self.deployment(&id)
    }

    fn apply(&self, id: &str, items: &mut [DeploymentItem], undoes: Option<&Deployment>) -> Result<()> {
        // Everything is staged and checked before the first folder is touched.
        for (n, i) in items.iter().enumerate() {
            let staged = Path::new(&i.scratch).join(STAGED);
            std::fs::create_dir_all(&i.scratch).at(Path::new(&i.scratch))?;
            let kept = undoes.and_then(|d| d.items[n].before.kept_at.as_deref());
            if let Some(link) = &i.after.link {
                folders::link(link, Path::new(&i.path).parent().unwrap_or(&staged), &staged)?;
            } else if let Some(kept) = kept {
                copy_tree(Path::new(kept), &staged)?;
            } else if let Some(r) = &i.after.release {
                let release = self.db().release(r)?;
                self.objects.materialize(&release.files, &staged)?;
            }
            if i.after.link.is_none()
                && i.after.digest.is_some()
                && bundle::read(&staged, Limits::default(), None)?.digest != *i.after.digest.as_ref().expect("checked")
            {
                return Err(Error::new("deploy.stageMismatch", &i.path));
            }
        }
        for (n, i) in items.iter().enumerate() {
            let (target, scratch) = (Path::new(&i.path), Path::new(&i.scratch));
            // Last look before the switch: an agent may have edited the folder while we staged.
            if !holds(&read_live(target), &i.before) {
                return Err(Error::new("plan.stale", &i.path));
            }
            self.journal_step(id, n, "moving")?;
            if target.symlink_metadata().is_ok() {
                rename(target, &scratch.join(BACKUP))?;
            }
            if i.after.digest.is_some() || i.after.link.is_some() {
                if let Some(p) = target.parent() {
                    std::fs::create_dir_all(p).at(p)?;
                }
                rename(&scratch.join(STAGED), target)?;
            }
            sync_dir(target.parent());
            self.journal_step(id, n, "moved")?;
        }
        for i in items.iter() {
            if !holds(&read_live(Path::new(&i.path)), &i.after) {
                return Err(Error::new("deploy.verifyFailed", &i.path));
            }
            // An edit can land between that last look and the move. It is in the backup, so nothing is lost yet.
            if !holds(&read_live(&Path::new(&i.scratch).join(BACKUP)), &i.before) {
                return Err(Error::new("plan.stale", &i.path));
            }
        }
        // Originals that a release cannot bring back exactly are kept; the rest is already in the store.
        for (n, i) in items.iter_mut().enumerate() {
            let backup = Path::new(&i.scratch).join(BACKUP);
            let Some(before) = i.before.release.as_deref().filter(|_| i.before.link.is_none()) else { continue };
            if needs_original(&backup, &self.db().release(before)?.files) {
                let dest = self.data.join("kept").join(format!("{id}-{n}"));
                // Copied, not moved: until the commit below, undoing still needs the backup.
                copy_tree(&backup, &dest)?;
                i.before.kept_at = Some(dest.to_string_lossy().into());
            }
        }
        let db = self.db();
        let tx = db.db.unchecked_transaction()?;
        for (n, i) in items.iter().enumerate() {
            tx.execute(
                "UPDATE deployment_items SET item = ?, step = 'done' WHERE deployment = ? AND idx = ?",
                params![serde_json::to_string(i)?, id, n as i64],
            )?;
            let c = &i.change;
            let binding = match undoes {
                // Held, so the next bulk update does not bring the bad version straight back.
                Some(d) => d.items[n].binding.clone().map(|b| Binding { held: true, ..b }),
                None => i.after.release.as_ref().zip(i.after.digest.as_ref()).map(|(r, d)| bound(c, r, d)),
            };
            match binding {
                Some(b) => db.set_binding(&b)?,
                None => db.delete_binding(&c.skill, &c.agent, &c.scope)?,
            }
        }
        tx.execute("UPDATE deployments SET state = ? WHERE id = ?", params![state_text(DeploymentState::Done), id])?;
        tx.commit()?;
        drop(db);
        // From here the deployment is final; leftovers are only disk space.
        for i in items.iter() {
            clean_scratch(Path::new(&i.scratch));
        }
        Ok(())
    }

    /// Puts folders back after a failure. Works from what is on disk, so it is safe to repeat.
    fn reverse(&self, id: &str, items: &[DeploymentItem]) -> DeploymentState {
        let mut ok = true;
        for (n, i) in items.iter().enumerate().rev() {
            let (target, scratch) = (Path::new(&i.path), Path::new(&i.scratch));
            let backup = scratch.join(BACKUP);
            let step = self.journal_read(id, n).unwrap_or_default();
            let restored = if step == "staged" {
                true
            } else if backup.symlink_metadata().is_ok() {
                // The new content may already be in place; move it aside, never delete it blindly.
                let cleared = target.symlink_metadata().is_err()
                    || (holds(&read_live(target), &i.after) && rename(target, &scratch.join(UNDONE)).is_ok());
                cleared && rename(&backup, target).is_ok()
            } else if i.before.digest.is_none() && i.before.link.is_none() && target.symlink_metadata().is_ok() {
                holds(&read_live(target), &i.after) && rename(target, &scratch.join(UNDONE)).is_ok()
            } else {
                // Either never moved, or already restored by an earlier attempt.
                holds(&read_live(target), &i.before)
            };
            let done = restored && self.keep_undone(id, n, i).is_ok();
            if done {
                clean_scratch(scratch);
            }
            ok &= done;
        }
        if ok { DeploymentState::Reversed } else { DeploymentState::NeedsAttention }
    }

    /// The folder being undone may have been worked in since. What its release cannot bring back is
    /// copied out before the scratch folder goes.
    fn keep_undone(&self, id: &str, n: usize, i: &DeploymentItem) -> Result<()> {
        let undone = Path::new(&i.scratch).join(UNDONE);
        let Some(release) = i.after.release.as_deref().filter(|_| i.after.link.is_none() && undone.is_dir()) else {
            return Ok(());
        };
        if needs_original(&undone, &self.db().release(release)?.files) {
            let dest = self.data.join("kept").join(format!("{id}-{n}-undone"));
            copy_tree(&undone, &dest)?;
            let after = Held { kept_at: Some(dest.to_string_lossy().into()), ..i.after.clone() };
            self.journal_item(id, n, &DeploymentItem { after, ..i.clone() })?;
        }
        Ok(())
    }

    /// Undoes deployments that were cut short, for example by a power loss.
    pub fn recover(&self) -> Result<Vec<String>> {
        let Ok(_lock) = self.lock() else {
            // Another Maski process is deploying right now; it owns the journal.
            return Ok(Vec::new());
        };
        let (running, finished): (Vec<Deployment>, Vec<Deployment>) =
            self.deployments()?.into_iter().partition(|d| d.state == DeploymentState::Running);
        // Finished, but the clean-up was cut short.
        for i in finished.iter().filter(|d| d.state == DeploymentState::Done).flat_map(|d| &d.items) {
            if Path::new(&i.scratch).is_dir() {
                clean_scratch(Path::new(&i.scratch));
            }
        }
        for d in &running {
            let state = self.reverse(&d.id, &d.items);
            self.journal_state(&d.id, state)?;
        }
        Ok(running.into_iter().map(|d| d.id).collect())
    }

    /// Tries again to put back the folders of a stuck deployment. Nothing in the way is overwritten.
    pub fn retry_restore(&self, id: &str) -> Result<Deployment> {
        let _lock = self.lock()?;
        let d = self.stuck(id)?;
        let state = self.reverse(id, &d.items);
        self.journal_state(id, state)?;
        self.rescan()?;
        if state != DeploymentState::Reversed {
            return Err(Error::new("deploy.needsAttention", id));
        }
        self.deployment(id)
    }

    /// The user dealt with the folders. No file is touched, so the kept copies stay where they are.
    pub fn settle(&self, id: &str) -> Result<Deployment> {
        let _lock = self.lock()?;
        self.stuck(id)?;
        self.journal_state(id, DeploymentState::Settled)?;
        self.deployment(id)
    }

    fn stuck(&self, id: &str) -> Result<Deployment> {
        let d = self.deployment(id)?;
        if d.state == DeploymentState::NeedsAttention { Ok(d) } else { Err(Error::new("deploy.notStuck", id)) }
    }

    /// One deployment at a time across the app and the command line.
    fn lock(&self) -> Result<File> {
        let p = self.data.join("deploy.lock");
        let f = File::options().create(true).truncate(false).write(true).open(&p).at(&p)?;
        // A program being started holds a copy of our open files for a moment, and with them a lock that
        // was already released. Only a lock that stays is another deployment.
        for _ in 0..25 {
            if f.try_lock().is_ok() {
                return Ok(f);
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Err(Error::new("deploy.busy", ""))
    }
}

/// `v3`, or the label when the user gave one.
pub fn name_of(r: &Release) -> String {
    r.label.clone().unwrap_or_else(|| format!("v{}", r.seq))
}

fn bound(c: &Change, release: &str, digest: &str) -> Binding {
    Binding {
        skill: c.skill.clone(),
        agent: c.agent.clone(),
        scope: c.scope.clone(),
        release: release.into(),
        digest: digest.into(),
        held: false,
        ignored: None,
    }
}

fn planned(c: &Change, folder: &str, path: &str, digest: &str) -> Placement {
    Placement {
        skill: c.skill.clone(),
        folder: folder.into(),
        agent: Some(c.agent.clone()),
        scope: c.scope.clone(),
        path: path.into(),
        real: path.into(),
        link: None,
        state: PlacementState::Ok,
        digest: Some(digest.into()),
        files: 0,
        bytes: 0,
        md: None,
        plugin: None,
    }
}

/// Used by callers that only need to know where an agent's folder is.
pub fn target_path(env: &Env, projects: &[Project], agent: &str, scope: &str, skill: &str) -> Result<PathBuf> {
    let a = scan::agent(agent)?;
    scan::folder_dir(env, projects, scan::install_folder(a, scope), scope)
        .map(|d| d.join(skill))
        .ok_or_else(|| Error::new("project.notFound", scope))
}
