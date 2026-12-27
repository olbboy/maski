//! Finds every skill folder on the machine and works out which copy each agent actually loads.
use crate::agents::{AGENTS, Agent, Collision, Env, GLOBAL, SHARED, find};
use crate::bundle::{self, HashCache, Limits};
use crate::model::Project;
use crate::skillmd::{self, SkillMd};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlacementState {
    Ok,
    /// A symlink whose target is gone.
    BrokenLink,
    /// The folder has no SKILL.md, so no agent loads it.
    NoSkillFile,
    TooLarge,
    Unreadable,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Placement {
    /// Folder name, which is the identity every agent uses. Plugin skills are `plugin:skill`.
    pub skill: String,
    /// Contract path of the parent folder, such as `~/.claude/skills`.
    pub folder: String,
    /// Agent whose own folder this is, when Maski can deploy there.
    pub agent: Option<String>,
    /// `global` or a project id.
    pub scope: String,
    pub path: String,
    /// Resolved location. Two placements with the same one are the same files.
    pub real: String,
    pub link: Option<String>,
    pub state: PlacementState,
    pub digest: Option<String>,
    pub files: u32,
    #[ts(type = "number")]
    pub bytes: u64,
    pub md: Option<SkillMd>,
    /// Set for skills owned by a plugin or a cloud sync. Maski never writes there.
    pub plugin: Option<String>,
}

#[derive(Debug, Default)]
pub struct Inventory {
    pub placements: Vec<Placement>,
}

struct Root {
    folder: String,
    agent: Option<String>,
    scope: String,
    dir: PathBuf,
    plugin: Option<String>,
}

/// The agent that owns a contract folder, if it is one Maski installs into.
pub fn owner(folder: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|a| a.global_dir == folder || a.project_dir == Some(folder))
}

/// Folder an agent installs into. Agents without a project folder of their own use the shared one.
pub fn install_folder(agent: &Agent, scope: &str) -> &'static str {
    if scope == GLOBAL { agent.global_dir } else { agent.project_dir.unwrap_or(".agents/skills") }
}

pub fn folder_dir(env: &Env, projects: &[Project], folder: &str, scope: &str) -> Option<PathBuf> {
    if scope == GLOBAL {
        return Some(env.resolve(folder));
    }
    let p = projects.iter().find(|p| p.id == scope)?;
    Some(folder.split('/').fold(PathBuf::from(&p.path), |d, part| d.join(part)))
}

fn roots(env: &Env, projects: &[Project]) -> Vec<Root> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |folder: &str, scope: &str| {
        if !seen.insert((folder.to_string(), scope.to_string())) {
            return;
        }
        let Some(dir) = folder_dir(env, projects, folder, scope) else { return };
        out.push(Root {
            folder: folder.into(),
            agent: owner(folder).map(|a| a.id.into()),
            scope: scope.into(),
            dir,
            plugin: None,
        });
    };
    for a in AGENTS {
        for f in std::iter::once(&a.global_dir).chain(a.reads_global) {
            add(f, GLOBAL);
        }
    }
    for p in projects.iter().filter(|p| p.exists) {
        for a in AGENTS {
            for f in a.project_dir.iter().chain(a.reads_project) {
                add(f, &p.id);
            }
        }
    }
    out.extend(plugin_roots(env));
    out
}

/// Plugin caches and the claude.ai sync folder: shown so the picture is complete, never written.
fn plugin_roots(env: &Env) -> Vec<Root> {
    let mut found: BTreeMap<PathBuf, (String, &str)> = BTreeMap::new();
    let listing = env.resolve("~/.claude/plugins/installed_plugins.json");
    if let Some(json) = std::fs::read(listing).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        && let Some(plugins) = json["plugins"].as_object()
    {
        for (key, installs) in plugins {
            let name = key.split('@').next().unwrap_or(key).to_string();
            for i in installs.as_array().into_iter().flatten() {
                if let Some(p) = i["installPath"].as_str() {
                    found.insert(Path::new(p).join("skills"), (name.clone(), "~/.claude/plugins"));
                }
            }
        }
    }
    found.insert(env.resolve("~/.claude/skills/synced"), ("claude.ai".into(), "~/.claude/plugins"));
    for (base, depth, folder) in [
        ("~/.codex/plugins/cache", 4, "~/.codex/plugins"),
        ("~/.gemini/config/plugins", 2, "~/.gemini/plugins"),
        ("~/.cursor/plugins/cache", 4, "~/.cursor/plugins"),
    ] {
        let base = env.resolve(base);
        let walker = walkdir::WalkDir::new(&base).min_depth(depth).max_depth(depth).into_iter().flatten();
        for e in walker.filter(|e| e.file_name() == "skills" && e.path().is_dir()) {
            // <market>/<plugin>/<version>/skills or <plugin>/skills.
            let up = if depth == 4 { 2 } else { 1 };
            let name = e.path().ancestors().nth(up).and_then(|p| p.file_name()).unwrap_or_default();
            found.insert(e.path().into(), (name.to_string_lossy().into(), folder));
        }
    }
    found
        .into_iter()
        .filter(|(dir, _)| dir.is_dir())
        .map(|(dir, (plugin, folder))| Root {
            folder: folder.into(),
            agent: None,
            scope: GLOBAL.into(),
            dir,
            plugin: Some(plugin),
        })
        .collect()
}

pub fn scan(env: &Env, projects: &[Project], cache: &HashCache) -> Inventory {
    let mut entries = Vec::new();
    for root in roots(env, projects) {
        let Ok(list) = std::fs::read_dir(&root.dir) else { continue };
        for e in list.flatten() {
            let Ok(name) = e.file_name().into_string() else { continue };
            let is_link = e.file_type().is_ok_and(|t| t.is_symlink());
            let is_dir = e.path().is_dir();
            // Plain files and links to files are not skills. A dangling link is worth reporting.
            let dangling = is_link && !e.path().exists();
            let synced = root.folder == "~/.claude/skills" && name == "synced";
            if name.starts_with('.') || synced || !(is_dir || dangling) {
                continue;
            }
            entries.push(Placement {
                skill: root.plugin.as_ref().map_or(name.clone(), |p| format!("{p}:{name}")),
                folder: root.folder.clone(),
                agent: root.agent.clone(),
                scope: root.scope.clone(),
                real: e.path().canonicalize().unwrap_or(e.path()).to_string_lossy().into(),
                link: is_link.then(|| std::fs::read_link(e.path()).ok().map(|p| p.to_string_lossy().into())).flatten(),
                path: e.path().to_string_lossy().into(),
                state: if dangling { PlacementState::BrokenLink } else { PlacementState::Ok },
                digest: None,
                files: 0,
                bytes: 0,
                md: None,
                plugin: root.plugin.clone(),
            });
        }
    }
    // Many placements are links to one folder, so each real folder is read once.
    let reals: HashSet<String> =
        entries.iter().filter(|p| p.state == PlacementState::Ok).map(|p| p.real.clone()).collect();
    let read: HashMap<String, Content> =
        reals.into_par_iter().map(|r| (r.clone(), read_content(Path::new(&r), cache))).collect();
    for p in &mut entries {
        if let Some(c) = read.get(&p.real).filter(|_| p.state == PlacementState::Ok) {
            p.state = c.state;
            p.digest.clone_from(&c.digest);
            p.files = c.files;
            p.bytes = c.bytes;
            p.md.clone_from(&c.md);
        }
    }
    entries.sort_by(|a, b| (&a.skill, &a.scope, &a.folder).cmp(&(&b.skill, &b.scope, &b.folder)));
    Inventory { placements: entries }
}

struct Content {
    state: PlacementState,
    digest: Option<String>,
    files: u32,
    bytes: u64,
    md: Option<SkillMd>,
}

fn read_content(dir: &Path, cache: &HashCache) -> Content {
    let empty = |state| Content { state, digest: None, files: 0, bytes: 0, md: None };
    let md = match std::fs::read(dir.join("SKILL.md")) {
        Ok(b) => skillmd::parse(&String::from_utf8_lossy(&b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return empty(PlacementState::NoSkillFile),
        Err(_) => return empty(PlacementState::Unreadable),
    };
    match bundle::read(dir, Limits::default(), Some(cache)) {
        Ok(b) => Content {
            state: PlacementState::Ok,
            digest: Some(b.digest),
            files: b.files.len() as u32,
            bytes: b.bytes,
            md: Some(md),
        },
        Err(e) => {
            let large = matches!(e.code, "bundle.tooLarge" | "bundle.tooManyFiles");
            Content { md: Some(md), ..empty(if large { PlacementState::TooLarge } else { PlacementState::Unreadable }) }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LoadState {
    /// The agent does not see this skill at all.
    Absent,
    /// One version reaches the agent, and which one is documented.
    Loaded,
    /// The agent lists several different versions at once.
    Several,
    /// Several versions are present and the vendor does not document which wins.
    Unclear,
}

/// What one agent loads for one skill when working in one scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Effective {
    pub agent: String,
    pub state: LoadState,
    /// The winning placement, or the first one when there is no single winner.
    pub path: Option<String>,
    pub folder: Option<String>,
    pub from_scope: Option<String>,
    pub digest: Option<String>,
    /// Other copies the agent can also see, in reading order.
    pub hidden: Vec<String>,
}

/// `placements` must all be for the same skill.
pub fn effective(agent: &Agent, scope: &str, placements: &[&Placement]) -> Effective {
    let global = (GLOBAL, agent.reads_global);
    let order: Vec<(&str, &[&str])> = if scope == GLOBAL {
        vec![global]
    } else if agent.project_first {
        vec![(scope, agent.reads_project), global]
    } else {
        vec![global, (scope, agent.reads_project)]
    };
    let mut seen_real = HashSet::new();
    let mut visible: Vec<&Placement> = Vec::new();
    for (s, folders) in order {
        for f in folders {
            let hit =
                placements.iter().find(|p| p.scope == s && p.folder == *f && p.state != PlacementState::BrokenLink);
            if let Some(p) = hit.filter(|p| p.state != PlacementState::NoSkillFile)
                && seen_real.insert(p.real.as_str())
            {
                visible.push(p);
            }
        }
    }
    let Some(first) = visible.first() else {
        return Effective {
            agent: agent.id.into(),
            state: LoadState::Absent,
            path: None,
            folder: None,
            from_scope: None,
            digest: None,
            hidden: Vec::new(),
        };
    };
    let differs = |p: &&&Placement| p.digest != first.digest || p.digest.is_none();
    let state = if !visible[1..].iter().any(|p| differs(&p)) {
        LoadState::Loaded
    } else {
        match agent.collision {
            Collision::KeepsAll => LoadState::Several,
            Collision::Undocumented => LoadState::Unclear,
            Collision::FirstWins => {
                let rival = visible[1..].iter().any(|p| p.scope == first.scope && differs(&p));
                if agent.same_scope_unclear && rival { LoadState::Unclear } else { LoadState::Loaded }
            }
        }
    };
    Effective {
        agent: agent.id.into(),
        state,
        path: Some(first.path.clone()),
        folder: Some(first.folder.clone()),
        from_scope: Some(first.scope.clone()),
        digest: first.digest.clone(),
        hidden: visible[1..].iter().map(|p| p.path.clone()).collect(),
    }
}

/// Every agent that would read `folder` in `scope`, apart from the one it belongs to.
pub fn readers(folder: &str, scope: &str) -> Vec<&'static Agent> {
    AGENTS
        .iter()
        .filter(|a| a.id != SHARED)
        .filter(|a| if scope == GLOBAL { a.reads_global.contains(&folder) } else { a.reads_project.contains(&folder) })
        .collect()
}

pub fn agent(id: &str) -> crate::error::Result<&'static Agent> {
    find(id).ok_or_else(|| crate::error::Error::new("agent.unknown", id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(folder: &str, scope: &str, digest: &str) -> Placement {
        Placement {
            skill: "s".into(),
            folder: folder.into(),
            agent: owner(folder).map(|a| a.id.into()),
            scope: scope.into(),
            path: format!("{scope}/{folder}/s"),
            real: format!("{scope}/{folder}/s"),
            link: None,
            state: PlacementState::Ok,
            digest: Some(digest.into()),
            files: 1,
            bytes: 1,
            md: None,
            plugin: None,
        }
    }

    fn eff(agent: &str, scope: &str, list: &[Placement]) -> (LoadState, Option<String>) {
        let e = effective(find(agent).unwrap(), scope, &list.iter().collect::<Vec<_>>());
        (e.state, e.digest)
    }

    #[test]
    fn claude_prefers_the_personal_copy_over_the_project_one() {
        let list = [at(".claude/skills", "p1", "project"), at("~/.claude/skills", GLOBAL, "personal")];
        assert_eq!(eff("claude", "p1", &list), (LoadState::Loaded, Some("personal".into())));
        assert_eq!(eff("copilot", "p1", &list), (LoadState::Loaded, Some("project".into())));
    }

    #[test]
    fn codex_lists_both_and_cursor_is_undocumented() {
        let list = [at("~/.agents/skills", GLOBAL, "a"), at("~/.codex/skills", GLOBAL, "b")];
        assert_eq!(eff("codex", GLOBAL, &list).0, LoadState::Several);
        assert_eq!(eff("cursor", GLOBAL, &list).0, LoadState::Unclear);
        assert_eq!(eff("gemini", GLOBAL, &list), (LoadState::Loaded, Some("a".into())));
        assert_eq!(eff("claude", GLOBAL, &list).0, LoadState::Absent);
    }

    #[test]
    fn identical_copies_are_not_a_conflict() {
        let list = [at("~/.agents/skills", GLOBAL, "a"), at("~/.codex/skills", GLOBAL, "a")];
        assert_eq!(eff("codex", GLOBAL, &list).0, LoadState::Loaded);
    }

    #[test]
    fn same_scope_order_is_not_guessed_when_undocumented() {
        let list = [at("~/.config/opencode/skills", GLOBAL, "a"), at("~/.claude/skills", GLOBAL, "b")];
        assert_eq!(eff("opencode", GLOBAL, &list).0, LoadState::Unclear);
        let list = [at(".opencode/skills", "p", "a"), at("~/.claude/skills", GLOBAL, "b")];
        assert_eq!(eff("opencode", "p", &list), (LoadState::Loaded, Some("a".into())));
    }

    #[test]
    fn links_are_followed_once_and_broken_ones_are_reported() {
        let t = tempfile::tempdir().unwrap();
        let env = Env { home: t.path().into(), vars: HashMap::new() };
        let real = t.path().join(".agents/skills/demo");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("SKILL.md"), "---\nname: demo\ndescription: d\n---\n").unwrap();
        std::fs::create_dir_all(t.path().join(".claude/skills/empty")).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&real, t.path().join(".claude/skills/demo")).unwrap();
            std::os::unix::fs::symlink("/nope", t.path().join(".claude/skills/gone")).unwrap();
        }
        let inv = scan(&env, &[], &HashCache::default());
        let state = |s: &str, f: &str| inv.placements.iter().find(|p| p.skill == s && p.folder == f).unwrap();
        assert_eq!(state("empty", "~/.claude/skills").state, PlacementState::NoSkillFile);
        #[cfg(unix)]
        {
            assert_eq!(state("gone", "~/.claude/skills").state, PlacementState::BrokenLink);
            let (a, b) = (state("demo", "~/.claude/skills"), state("demo", "~/.agents/skills"));
            assert!(a.digest == b.digest && a.real == b.real && a.link.is_some() && b.link.is_none());
        }
    }

    #[test]
    fn plugin_skills_are_listed_but_not_owned() {
        let t = tempfile::tempdir().unwrap();
        let env = Env { home: t.path().into(), vars: HashMap::new() };
        let install = t.path().join("cache/tools/1.0");
        std::fs::create_dir_all(install.join("skills/ship")).unwrap();
        std::fs::write(install.join("skills/ship/SKILL.md"), "---\nname: ship\n---\n").unwrap();
        std::fs::create_dir_all(t.path().join(".claude/plugins")).unwrap();
        let listing = serde_json::json!({"plugins": {"tools@market": [{"installPath": install}]}});
        std::fs::write(t.path().join(".claude/plugins/installed_plugins.json"), listing.to_string()).unwrap();
        let inv = scan(&env, &[], &HashCache::default());
        assert_eq!(inv.placements.len(), 1);
        assert_eq!((inv.placements[0].skill.as_str(), inv.placements[0].agent.as_deref()), ("tools:ship", None));
    }
}
