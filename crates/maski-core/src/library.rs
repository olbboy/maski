//! `Maski` is the whole application behind one type. Other files add methods to it by topic.
use crate::agents::{Env, SHARED, find};
use crate::bundle::{self, Bundle, BundleFile, HashCache, Limits};
use crate::error::{At, Error, Result};
use crate::lint::{self, Lint};
use crate::model::*;
use crate::objects::Objects;
use crate::risk::{self, RiskLevel};
use crate::scan::{self, Inventory};
use crate::skillmd;
use crate::store::Store;
use parking_lot::{Mutex, ReentrantMutex, ReentrantMutexGuard};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Maski {
    pub(crate) env: Env,
    pub(crate) data: PathBuf,
    pub(crate) objects: Objects,
    /// Reentrant, because methods that hold it call other methods that take it. A plain mutex froze
    /// the app when one statement asked for the store twice.
    store: ReentrantMutex<Store>,
    cache: HashCache,
    inventory: Mutex<Option<Arc<Inventory>>>,
}

/// Where the app keeps its data: `MASKI_DATA`, or the platform's application data folder.
pub fn default_data_dir(env: &Env) -> Option<PathBuf> {
    match env.vars.get("MASKI_DATA").filter(|v| !v.is_empty()) {
        Some(dir) => Some(dir.into()),
        // Version 0.1 used `Maski/registry.json`; a separate folder leaves it untouched.
        None => Some(dirs::data_dir()?.join("Maski").join("v1")),
    }
}

impl Maski {
    pub fn open(env: Env, data: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data).at(&data)?;
        let store = Store::open(&data.join("maski.db"))?;
        let cache = store.load_cache()?;
        let me = Self {
            objects: Objects::open(data.join("objects"))?,
            env,
            data,
            store: ReentrantMutex::new(store),
            cache,
            inventory: Mutex::new(None),
        };
        me.recover()?;
        me.refresh_risk()?;
        Ok(me)
    }

    /// Judges releases stored under older rules again. Their content never changes, only the verdict.
    fn refresh_risk(&self) -> Result<()> {
        let db = self.db();
        for r in db.releases()?.iter().filter(|r| r.risk.ruleset != risk::RULESET) {
            let risk = risk::assess(&r.files, &r.issues, &r.md, |f| self.objects.get(&f.sha256).ok());
            db.set_risk(&r.id, &risk)?;
        }
        Ok(())
    }

    pub(crate) fn db(&self) -> ReentrantMutexGuard<'_, Store> {
        self.store.lock()
    }

    /// The last scan, or a new one when nothing is remembered.
    pub fn inventory(&self) -> Result<Arc<Inventory>> {
        if let Some(i) = self.inventory.lock().as_ref() {
            return Ok(i.clone());
        }
        self.rescan()
    }

    pub fn rescan(&self) -> Result<Arc<Inventory>> {
        let projects = self.db().projects()?;
        let fresh = Arc::new(scan::scan(&self.env, &projects, &self.cache));
        self.db().save_cache(&self.cache)?;
        *self.inventory.lock() = Some(fresh.clone());
        Ok(fresh)
    }

    pub(crate) fn forget_inventory(&self) {
        *self.inventory.lock() = None;
    }

    // ---- releases

    /// Stores the folder's content as a release. The same content is never stored twice.
    pub fn import_folder(&self, skill: &str, dir: &Path, origin: Origin, status: ReleaseStatus) -> Result<Release> {
        // No cache: what is stored must be exactly the bytes on disk now.
        let bundle = bundle::read(dir, Limits::default(), None)?;
        self.import_bundle(skill, &bundle, origin, status, None)
    }

    pub(crate) fn import_bundle(
        &self,
        skill: &str,
        bundle: &Bundle,
        origin: Origin,
        status: ReleaseStatus,
        parent: Option<String>,
    ) -> Result<Release> {
        let mut contents = Vec::with_capacity(bundle.files.len());
        for f in &bundle.files {
            let bytes = if f.link.is_none() {
                let p = bundle.root.join(&f.path);
                std::fs::read(&p).at(&p)?
            } else {
                Vec::new()
            };
            contents.push((f.clone(), bytes));
        }
        self.import_files(skill, contents, bundle.issues.clone(), origin, status, parent)
    }

    pub(crate) fn import_files(
        &self,
        skill: &str,
        contents: Vec<(BundleFile, Vec<u8>)>,
        issues: Vec<bundle::BundleIssue>,
        origin: Origin,
        status: ReleaseStatus,
        parent: Option<String>,
    ) -> Result<Release> {
        check_skill_name(skill)?;
        let mut files = Vec::with_capacity(contents.len());
        for (mut f, bytes) in contents {
            if !bundle::is_safe_relative(&f.path) {
                return Err(Error::new("bundle.unsafePath", f.path));
            }
            if f.link.is_none() {
                f.sha256 = self.objects.put(&bytes)?;
                f.size = bytes.len() as u64;
            }
            files.push(f);
        }
        if !files.iter().any(|f| f.path == "SKILL.md") {
            return Err(Error::new("release.noSkillFile", skill));
        }
        let digest = bundle::digest_of(&files);
        let db = self.db();
        if let Some(mut known) = db.release_by_digest(skill, &digest)? {
            // Content kept earlier, or fetched but not read yet, becomes a full release once the user
            // records it from a folder that is already in use.
            if matches!(known.status, ReleaseStatus::Snapshot | ReleaseStatus::Candidate)
                && status == ReleaseStatus::Ready
            {
                known.status = status;
                db.update_release(&known)?;
            }
            return Ok(known);
        }
        let md = skillmd::parse(&String::from_utf8_lossy(&self.file_of(&files, "SKILL.md")?));
        let risk = risk::assess(&files, &issues, &md, |f| self.objects.get(&f.sha256).ok());
        let release = Release {
            id: new_id(),
            skill: skill.into(),
            seq: db.next_seq(skill)?,
            label: None,
            digest,
            parent,
            origin,
            note: String::new(),
            status,
            bytes: files.iter().map(|f| f.size).sum(),
            files,
            issues,
            md,
            risk,
            raised: None,
            created_at: now(),
        };
        db.insert_release(&release)?;
        Ok(release)
    }

    pub(crate) fn file_of(&self, files: &[BundleFile], path: &str) -> Result<Vec<u8>> {
        let f = files.iter().find(|f| f.path == path).ok_or_else(|| Error::new("release.noFile", path))?;
        match &f.link {
            Some(target) => Ok(target.as_bytes().to_vec()),
            None => self.objects.get(&f.sha256),
        }
    }

    pub fn edit_release(&self, id: &str, edit: ReleaseEdit) -> Result<Release> {
        let db = self.db();
        let mut r = db.release(id)?;
        if let Some(l) = edit.label {
            r.label = Some(l.trim().to_string()).filter(|l| !l.is_empty());
        }
        if let Some(n) = edit.note {
            r.note = n.trim().into();
        }
        if let Some(level) = edit.raised {
            if level < r.risk.level {
                return Err(Error::new("release.riskBelowComputed", id));
            }
            r.raised = Some(level).filter(|l| *l > r.risk.level);
        }
        if let Some(s) = edit.status {
            r.status = s;
        }
        db.update_release(&r)?;
        Ok(r)
    }

    pub fn lints(&self, r: &Release, agent: &str) -> Vec<Lint> {
        find(agent).map(|a| lint::check(&r.skill, &r.md, a)).unwrap_or_default()
    }

    // ---- attestations

    pub fn attest(&self, new: NewAttestation) -> Result<Attestation> {
        let agent = scan::agent(&new.agent)?;
        if agent.id == SHARED {
            // A shared folder is not something a person can test in; a real agent is.
            return Err(Error::new("attest.needsAgent", agent.id));
        }
        let db = self.db();
        db.release(&new.release)?;
        let a = Attestation {
            id: new_id(),
            release: new.release,
            agent: new.agent,
            agent_version: new.agent_version.filter(|v| !v.trim().is_empty()),
            model: new.model.filter(|v| !v.trim().is_empty()),
            effort: new.effort.filter(|v| !v.trim().is_empty()),
            verdict: new.verdict,
            note: new.note.trim().into(),
            evidence: new.evidence,
            created_at: now(),
        };
        db.insert_attestation(&a)?;
        Ok(a)
    }

    // ---- projects

    pub fn add_project(&self, path: &str) -> Result<Project> {
        let real = Path::new(path).canonicalize().at(Path::new(path))?;
        if !real.is_dir() {
            return Err(Error::new("project.notFolder", path));
        }
        if real == self.env.home.canonicalize().unwrap_or(self.env.home.clone()) {
            // Its `.claude/skills` is the global folder, so it would be managed twice.
            return Err(Error::new("project.isHome", path));
        }
        let path = simplify(&real);
        let db = self.db();
        if let Some(known) = db.projects()?.into_iter().find(|p| p.path == path) {
            return Ok(known);
        }
        let name = real.file_name().unwrap_or_default().to_string_lossy().into();
        let p = Project { id: new_id(), name, path, exists: true };
        db.insert_project(&p)?;
        drop(db);
        self.forget_inventory();
        Ok(p)
    }

    /// Folders other agents already know as projects and that contain skills.
    pub fn suggest_projects(&self) -> Result<Vec<String>> {
        let mut found: Vec<String> = Vec::new();
        let claude = self.env.home.join(".claude.json");
        if let Some(v) = std::fs::read(claude).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
            found.extend(v["projects"].as_object().into_iter().flat_map(|m| m.keys().cloned()));
        }
        // `[projects."/path"]` headers; a full TOML parser is not needed for one key shape.
        if let Ok(text) = std::fs::read_to_string(self.env.resolve("~/.codex/config.toml")) {
            let keys = text.lines().filter_map(|l| l.trim().strip_prefix("[projects.\"")?.strip_suffix("\"]"));
            found.extend(keys.map(|k| k.replace("\\\\", "\\")));
        }
        let known: Vec<String> = self.db().projects()?.into_iter().map(|p| p.path).collect();
        let folders = [".claude/skills", ".agents/skills", ".codex/skills", ".cursor/skills", ".github/skills"];
        let has_skills = |p: &Path| folders.iter().any(|f| p.join(f).is_dir());
        found.retain(|p| {
            let path = Path::new(p);
            path != self.env.home && !known.contains(p) && has_skills(path)
        });
        found.sort();
        found.dedup();
        Ok(found)
    }

    pub fn settings(&self) -> Result<Settings> {
        self.db().value("settings")
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        self.db().set_value("settings", s)
    }
}

#[derive(Debug, Default, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, optional_fields)]
pub struct ReleaseEdit {
    pub label: Option<String>,
    pub note: Option<String>,
    pub raised: Option<RiskLevel>,
    pub status: Option<ReleaseStatus>,
}

#[derive(Debug, Clone, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewAttestation {
    pub release: String,
    pub agent: String,
    pub agent_version: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub verdict: Verdict,
    #[serde(default)]
    #[ts(as = "Option<String>")]
    pub note: String,
    pub evidence: Option<Evidence>,
}

impl NewAttestation {
    pub fn new(release: &str, agent: &str, verdict: Verdict) -> Self {
        Self {
            release: release.into(),
            agent: agent.into(),
            agent_version: None,
            model: None,
            effort: None,
            verdict,
            note: String::new(),
            evidence: None,
        }
    }
}

/// The name becomes a folder in several agents, so it must be a single harmless path component.
pub fn check_skill_name(name: &str) -> Result<()> {
    let ok = bundle::is_safe_relative(name)
        && !name.contains('/')
        && !name.starts_with('.')
        && name != "synced"
        && bundle::portability_issues(std::iter::once(name)).is_empty();
    if ok { Ok(()) } else { Err(Error::new("skill.badName", name)) }
}

/// Windows canonical paths carry a `\\?\` prefix that other programs do not expect.
pub(crate) fn simplify(path: &Path) -> String {
    let s = path.to_string_lossy();
    s.strip_prefix(r"\\?\").filter(|r| !r.starts_with("UNC")).unwrap_or(&s).to_string()
}
