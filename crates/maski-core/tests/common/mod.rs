#![allow(dead_code)]
use maski_core::Maski;
use maski_core::agents::Env;
use maski_core::deploy::{Change, Deployment};
use maski_core::library::NewAttestation;
use maski_core::model::{Origin, Release, ReleaseStatus, Verdict};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A throwaway machine: its own home folder, one project, and Maski's data.
pub struct Machine {
    pub dir: tempfile::TempDir,
    pub maski: Arc<Maski>,
    pub project: String,
}

pub fn skill(desc: &str, body: &str) -> String {
    format!("---\nname: demo\ndescription: {desc}\n---\n{body}\n")
}

impl Machine {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for d in ["home/.claude", "home/.codex", "home/.agents", "work/site"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        let maski = Arc::new(open(dir.path()));
        let project = maski.add_project(dir.path().join("work/site").to_str().unwrap()).unwrap().id;
        Self { dir, maski, project }
    }

    pub fn home(&self, rel: &str) -> PathBuf {
        self.dir.path().join("home").join(rel)
    }

    pub fn site(&self, rel: &str) -> PathBuf {
        self.dir.path().join("work/site").join(rel)
    }

    pub fn write(&self, path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Stores a ready release of `demo` whose SKILL.md has this body.
    pub fn release(&self, body: &str) -> Release {
        let src = self.dir.path().join("src").join(body.replace(|c: char| !c.is_alphanumeric(), "-"));
        self.write(&src.join("SKILL.md"), &skill("Use when testing", body));
        self.maski.import_folder("demo", &src, Origin::default(), ReleaseStatus::Ready).unwrap()
    }

    pub fn tested(&self, r: &Release, agent: &str) {
        self.maski.attest(NewAttestation::new(&r.id, agent, Verdict::Pass)).unwrap();
    }

    pub fn change(&self, agent: &str, scope: &str, r: Option<&Release>) -> Change {
        Change { skill: "demo".into(), agent: agent.into(), scope: scope.into(), release: r.map(|r| r.id.clone()) }
    }

    /// Plans and applies in one go, giving a reason in case one is needed.
    pub fn deploy(&self, changes: &[Change]) -> maski_core::Result<Deployment> {
        self.maski.rescan()?;
        let plan = self.maski.plan(changes)?;
        self.maski.deploy(changes, &plan.token, Some("test"))
    }
}

pub fn open(dir: &Path) -> Maski {
    // Only the system folders and the fake agents a test puts in `bin`, never the real ones.
    let mut path = vec![dir.join("bin")];
    if cfg!(windows) {
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    } else {
        path.extend(["/usr/bin", "/bin"].map(PathBuf::from));
    }
    let path = std::env::join_paths(path).unwrap().to_string_lossy().into_owned();
    let mut env = Env { home: dir.join("home"), vars: [("PATH".to_string(), path)].into_iter().collect() };
    // Most Windows programs, Node among them, do not start without it.
    if let Some(root) = std::env::var_os("SystemRoot") {
        env.vars.insert("SystemRoot".into(), root.to_string_lossy().into());
    }
    Maski::open(env, dir.join("data")).unwrap()
}

/// A link to a folder. The target is written with `/` and turned into what the system expects.
pub fn link_folder(to: impl AsRef<Path>, at: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(to.as_ref().to_string_lossy().replace('/', "\\"), at).unwrap();
}

/// A local repository standing in for GitHub.
pub struct Upstream(pub PathBuf);

impl Upstream {
    pub fn new(m: &Machine) -> Self {
        let dir = m.dir.path().join("upstream");
        std::fs::create_dir_all(&dir).unwrap();
        let u = Self(dir);
        u.git(&["init", "-q", "-b", "main"]);
        u
    }

    pub fn url(&self) -> String {
        format!("file://{}", self.0.display())
    }

    pub fn git(&self, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&self.0)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    pub fn commit(&self, files: &[(&str, &str)], message: &str) {
        for (path, text) in files {
            let p = self.0.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }
}

pub fn codes(plan: &maski_core::deploy::Plan) -> Vec<&str> {
    plan.items.iter().flat_map(|i| &i.notices).map(|n| n.code.as_str()).collect()
}

pub fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

/// Every file below `dir` with its text, so "nothing changed" can be asserted exactly.
pub fn tree(dir: &Path) -> Vec<(String, String)> {
    let mut out: Vec<_> = walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| !e.file_type().is_dir())
        .map(|e| {
            let text = std::fs::read_link(e.path()).map(|l| format!("-> {}", l.display()));
            let rel = e.path().strip_prefix(dir).unwrap().display().to_string();
            (rel, text.unwrap_or_else(|_| std::fs::read_to_string(e.path()).unwrap()))
        })
        .collect();
    out.sort();
    out
}
