//! Skills that come from a Git repository.
//!
//! The repository is fetched into a bare cache and read as objects. Nothing is checked out, so no
//! hook, filter or submodule from it can run. Everything fetched arrives as a candidate.
use crate::bundle::{self, BundleFile, BundleIssue, Limits, hash_bytes, is_safe_relative};
use crate::error::{At, Error, Result};
use crate::library::Maski;
use crate::model::*;
use crate::process;
use crate::skillmd;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;

/// Enough history to list what changed since the last check without cloning everything.
const DEPTH: &str = "--depth=60";
const LIMIT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteSkill {
    pub name: String,
    pub subdir: String,
    pub description: String,
    /// Already in the library under this name.
    pub known: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteListing {
    pub url: String,
    pub reference: Option<String>,
    pub commit: String,
    pub skills: Vec<RemoteSkill>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CheckResult {
    pub skill: String,
    /// `current`, `new` or `failed`.
    pub state: String,
    pub release: Option<String>,
    pub error: Option<String>,
}

struct Repo<'a> {
    maski: &'a Maski,
    git: PathBuf,
    dir: PathBuf,
    url: String,
}

/// Accepts what people paste: `owner/repo`, a GitHub page, an SSH address or a local folder.
/// Returns the address, and the branch and folder when the page address contains them.
pub fn parse_url(text: &str) -> Result<(String, Option<String>, Option<String>)> {
    let t = text.trim().trim_end_matches('/');
    let bad = || Error::new("source.badUrl", redact(text));
    if t.split_once("://").is_some_and(|(kind, rest)| has_secret(kind, rest)) {
        // The address is stored and written to lock files that are shared with a team.
        // Not repeated back either, because no pattern finds every way to write a password.
        return Err(Error::new("source.secretInUrl", ""));
    }
    if t.is_empty() || t.starts_with('-') || t.contains("::") || t.chars().any(|c| c.is_control() || c == ' ') {
        return Err(bad());
    }
    if let Some(rest) = t.strip_prefix("https://github.com/") {
        let parts: Vec<&str> = rest.splitn(5, '/').collect();
        let [owner, repo, tail @ ..] = parts.as_slice() else { return Err(bad()) };
        let url = format!("https://github.com/{owner}/{}", repo.trim_end_matches(".git"));
        return Ok(match tail {
            ["tree" | "blob", branch] => (url, Some((*branch).into()), None),
            ["tree" | "blob", branch, path] => {
                let dir = path.trim_end_matches("SKILL.md").trim_end_matches('/');
                (url, Some((*branch).into()), Some(dir.into()))
            }
            _ => (url, None, None),
        });
    }
    if ["https://", "ssh://", "file://"].iter().any(|p| t.starts_with(p)) || PathBuf::from(t).is_absolute() {
        return Ok((t.into(), None, None));
    }
    if let Some((user_host, path)) = t.split_once(':')
        && user_host.contains('@')
        && !path.is_empty()
    {
        return Ok((t.into(), None, None));
    }
    let short: Vec<&str> = t.split('/').collect();
    let word = |s: &&str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if short.len() == 2 && short.iter().all(word) {
        return Ok((format!("https://github.com/{t}"), None, None));
    }
    Err(bad())
}

impl Repo<'_> {
    fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        let mut c = Command::new(&self.git);
        // The user's own configuration stays active for credentials; these switch off what could run code.
        c.args(["-c", "core.hooksPath=/dev/null", "-c", "protocol.ext.allow=never", "-c", "core.fsmonitor=false"]);
        c.arg("--git-dir").arg(&self.dir).args(args);
        c.env_clear().envs(&self.maski.env.vars).env("HOME", &self.maski.env.home);
        c.env("GIT_TERMINAL_PROMPT", "0").env("GIT_ASKPASS", "").env("SSH_ASKPASS", "");
        c.env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes").env("LC_ALL", "C");
        let out = process::run(&mut c, LIMIT, None)?;
        if !out.ok {
            return Err(Error::new(git_error(&out.stderr), redact(&out.stderr)));
        }
        Ok(out.stdout)
    }

    fn text(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.git(args)?).trim().to_string())
    }

    fn fetch(&self, reference: Option<&str>) -> Result<String> {
        if !self.dir.join("HEAD").exists() {
            std::fs::create_dir_all(&self.dir).at(&self.dir)?;
            self.git(&["init", "--bare", "--quiet"])?;
        }
        let want = reference.unwrap_or("HEAD");
        if want.starts_with('-') || want.contains([':', ' ', '^', '~', '\\']) {
            return Err(Error::new("source.badReference", want));
        }
        self.git(&[
            "fetch",
            "--quiet",
            "--force",
            "--no-tags",
            "--no-recurse-submodules",
            DEPTH,
            "--",
            &self.url,
            want,
        ])?;
        self.text(&["rev-parse", "--verify", "FETCH_HEAD^{commit}"])
    }

    fn list(&self, commit: &str, subdir: &str) -> Result<Vec<Entry>> {
        let tree = if subdir.is_empty() { commit.to_string() } else { format!("{commit}:{subdir}") };
        let raw = self.git(&["ls-tree", "-r", "-z", "-l", "--full-tree", &tree])?;
        let mut out = Vec::new();
        for line in raw.split(|b| *b == 0).filter(|l| !l.is_empty()) {
            // `<mode> <type> <object> <size>\t<path>`
            let line = String::from_utf8_lossy(line);
            let Some((meta, path)) = line.split_once('\t') else { continue };
            let mut m = meta.split_whitespace();
            let (mode, _kind, id, size) = (m.next(), m.next(), m.next(), m.next());
            out.push(Entry {
                mode: mode.unwrap_or_default().into(),
                id: id.unwrap_or_default().into(),
                size: size.and_then(|s| s.parse().ok()).unwrap_or(0),
                path: path.into(),
            });
        }
        Ok(out)
    }

    fn blob(&self, id: &str) -> Result<Vec<u8>> {
        self.git(&["cat-file", "blob", id])
    }

    /// Reads one skill folder at a commit, with the same limits as a folder on disk.
    fn read(&self, commit: &str, subdir: &str) -> Result<Fetched> {
        let limits = Limits::default();
        let mut issues = Vec::new();
        let mut entries = self.list(commit, subdir)?;
        // The same content must give the same digest here and on disk, so the same names are left out.
        entries.retain_mut(|e| {
            e.path = e.path.nfc().collect();
            let skipped = e.path.split('/').find(|p| bundle::is_left_out(p));
            if let Some(name) = skipped.filter(|p| bundle::is_uncovered(p)) {
                let at = &e.path[..e.path.find(name).unwrap_or(0) + name.len()];
                if !issues.iter().any(|i: &BundleIssue| i.path == at) {
                    issues.push(BundleIssue { code: "uncoveredContent".into(), path: at.into() });
                }
            }
            skipped.is_none()
        });
        if entries.len() > limits.max_files {
            return Err(Error::new("bundle.tooManyFiles", subdir));
        }
        if entries.iter().map(|e| e.size).sum::<u64>() > limits.max_bytes {
            return Err(Error::new("bundle.tooLarge", subdir));
        }
        let mut files = Vec::new();
        let bodies = entries
            .par_iter()
            .map(|e| if e.mode == "160000" { Ok(Vec::new()) } else { self.blob(&e.id) })
            .collect::<Result<Vec<_>>>()?;
        for (e, bytes) in entries.into_iter().zip(bodies) {
            if e.mode == "160000" {
                issues.push(BundleIssue { code: "submodule".into(), path: e.path });
                continue;
            }
            if !is_safe_relative(&e.path) {
                return Err(Error::new("bundle.unsafePath", e.path));
            }
            if bytes.starts_with(b"version https://git-lfs") {
                issues.push(BundleIssue { code: "lfsPointer".into(), path: e.path.clone() });
            }
            let link = (e.mode == "120000").then(|| String::from_utf8_lossy(&bytes).into_owned());
            let file =
                BundleFile { path: e.path, sha256: String::new(), size: 0, executable: e.mode == "100755", link };
            files.push((file, bytes));
        }
        drop_stray_links(&mut files, &mut issues);
        issues.extend(bundle::portability_issues(files.iter().map(|f| f.0.path.as_str())));
        Ok(Fetched { files, issues })
    }

    fn changes(&self, from: Option<&str>, to: &str, subdir: &str) -> Vec<String> {
        let Some(from) = from else { return Vec::new() };
        let range = format!("{from}..{to}");
        let path = if subdir.is_empty() { "." } else { subdir };
        // The old commit can be missing from a shallow cache; then there is simply no list.
        self.text(&["log", "--format=%s", "-n", "20", &range, "--", path])
            .map(|t| t.lines().map(Into::into).collect())
            .unwrap_or_default()
    }
}

struct Entry {
    mode: String,
    id: String,
    size: u64,
    path: String,
}

struct Fetched {
    files: Vec<(BundleFile, Vec<u8>)>,
    issues: Vec<BundleIssue>,
}

/// Drops links that a folder on disk would not keep either: leading outside, to itself or to nothing.
fn drop_stray_links(files: &mut Vec<(BundleFile, Vec<u8>)>, issues: &mut Vec<BundleIssue>) {
    // Dropping one link can leave another without a goal, hence the loop.
    loop {
        let known: HashSet<String> = files
            .iter()
            .flat_map(|(f, _)| f.path.match_indices('/').map(|(i, _)| f.path[..i].to_string()).chain([f.path.clone()]))
            .collect();
        let stray = files.iter().position(|(f, _)| {
            f.link
                .as_deref()
                .is_some_and(|t| !bundle::link_stays_inside(&f.path, t) || !known.contains(&goal(&f.path, t)))
        });
        let Some(n) = stray else { return };
        issues.push(BundleIssue { code: "linkEscapes".into(), path: files.remove(n).0.path });
    }
}

fn goal(path: &str, target: &str) -> String {
    let mut at: Vec<&str> = path.split('/').collect();
    at.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(at.pop()),
            _ => at.push(part),
        }
    }
    at.join("/")
}

fn git_error(stderr: &str) -> &'static str {
    let t = stderr.to_lowercase();
    if ["authentication", "could not read username", "permission denied", "403"].iter().any(|s| t.contains(s)) {
        "source.needsLogin"
    } else if t.contains("not found") || t.contains("does not exist") || t.contains("not appear to be a git") {
        "source.notFound"
    } else if t.contains("couldn't find remote ref") {
        "source.noReference"
    } else if t.contains("could not resolve host") || t.contains("timed out") || t.contains("unable to access") {
        "source.offline"
    } else {
        "source.gitFailed"
    }
}

fn has_secret(kind: &str, rest: &str) -> bool {
    let host = rest.split('/').next().unwrap_or_default();
    match host.rsplit_once('@') {
        Some((who, _)) => who.contains(':') || kind != "ssh",
        // `name:pass/word@host` splits early; what follows the colon is then no port number.
        None => {
            rest.contains('@')
                && host.split_once(':').is_some_and(|(_, port)| !port.bytes().all(|b| b.is_ascii_digit()))
        }
    }
}

/// Removes credentials embedded in an address before the text is stored or shown.
fn redact(text: &str) -> String {
    static USERINFO: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"://[^/\n]*@").expect("static"));
    USERINFO.replace_all(text, "://").chars().take(400).collect()
}

fn skill_name(url: &str, subdir: &str) -> String {
    let from = if subdir.is_empty() { url.trim_end_matches(".git") } else { subdir };
    from.rsplit(['/', ':', '\\']).next().unwrap_or(from).into()
}

impl Maski {
    fn repo(&self, url: &str) -> Result<Repo<'_>> {
        let git = process::which(&self.env, "git").ok_or_else(|| Error::new("source.noGit", ""))?;
        let dir = self.data.join("git").join(&hash_bytes(url.as_bytes())[..24]);
        Ok(Repo { maski: self, git, dir, url: url.into() })
    }

    /// Lists the skills in a repository without importing anything.
    pub fn browse_source(&self, text: &str, reference: Option<&str>) -> Result<RemoteListing> {
        let (url, branch, under) = parse_url(text)?;
        let reference = reference.map(str::trim).filter(|r| !r.is_empty()).map(Into::into).or(branch);
        let repo = self.repo(&url)?;
        let commit = repo.fetch(reference.as_deref())?;
        let known: Vec<String> = self.db().releases()?.into_iter().map(|r| r.skill).collect();
        let under = under.unwrap_or_default();
        let entries = repo.list(&commit, "")?;
        let mut skills = entries
            .par_iter()
            .filter_map(|e| {
                // `docs/NOTASKILL.md` also ends with the name, so the folder boundary is checked too.
                let dir = if e.path == "SKILL.md" { "" } else { e.path.strip_suffix("/SKILL.md")? };
                let inside = under.is_empty() || dir == under || dir.starts_with(&format!("{under}/"));
                inside.then_some((e, dir))
            })
            .map(|(e, dir)| {
                let md = skillmd::parse(&String::from_utf8_lossy(&repo.blob(&e.id)?));
                let name = skill_name(&url, dir);
                let known = known.contains(&name);
                Ok(RemoteSkill { known, name, subdir: dir.into(), description: md.description })
            })
            .collect::<Result<Vec<_>>>()?;
        skills.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(RemoteListing { url, reference, commit, skills })
    }

    /// Imports folders from a repository as candidates and remembers where they came from.
    pub fn import_source(&self, url: &str, reference: Option<&str>, subdirs: &[String]) -> Result<Vec<Release>> {
        let (url, ..) = parse_url(url)?;
        let repo = self.repo(&url)?;
        let commit = repo.fetch(reference)?;
        let mut out = Vec::new();
        for subdir in subdirs {
            let skill = skill_name(&url, subdir);
            let source = Source {
                skill: skill.clone(),
                url: url.clone(),
                subdir: subdir.clone(),
                reference: reference.map(Into::into),
                commit: None,
                checked_at: None,
                error: None,
            };
            let (release, _) = self.take(&repo, &source, &commit)?;
            self.db().set_source(&Source { commit: Some(commit.clone()), checked_at: Some(now()), ..source })?;
            out.push(release);
        }
        Ok(out)
    }

    /// Fetches one exact content, as named by a lock file. Anything else leaves no trace.
    pub(crate) fn import_exact(
        &self,
        skill: &str,
        url: &str,
        subdir: &str,
        commit: &str,
        digest: &str,
    ) -> Result<Release> {
        let (url, ..) = parse_url(url)?;
        let differs = || Error::new("lock.contentDiffers", skill);
        if skill_name(&url, subdir) != skill {
            return Err(differs());
        }
        let repo = self.repo(&url)?;
        let at = repo.fetch(Some(commit))?;
        let mut files = Vec::new();
        for (mut f, bytes) in repo.read(&at, subdir)?.files {
            if f.link.is_none() {
                (f.sha256, f.size) = (hash_bytes(&bytes), bytes.len() as u64);
            }
            files.push(f);
        }
        if bundle::digest_of(&files) != digest {
            return Err(differs());
        }
        let source = Source {
            skill: skill.into(),
            url,
            subdir: subdir.into(),
            // Following a fixed commit would never report updates, so the default branch is followed.
            reference: None,
            commit: None,
            checked_at: None,
            error: None,
        };
        let (release, _) = self.take(&repo, &source, &at)?;
        if !self.db().sources()?.iter().any(|s| s.skill == skill) {
            self.db().set_source(&source)?;
        }
        Ok(release)
    }

    /// Returns the release for this commit and whether its content is new to the library.
    fn take(&self, repo: &Repo, s: &Source, commit: &str) -> Result<(Release, bool)> {
        let got = repo.read(commit, &s.subdir)?;
        let before = self.db().releases_of(&s.skill)?;
        let parent = before.iter().find(|r| r.origin.kind == "git" && r.origin.url.as_deref() == Some(&s.url));
        let origin = Origin {
            kind: "git".into(),
            url: Some(s.url.clone()),
            subdir: Some(s.subdir.clone()),
            reference: s.reference.clone(),
            commit: Some(commit.into()),
            ..Origin::default()
        };
        let parent = parent.map(|p| p.id.clone());
        let mut r = self.import_files(&s.skill, got.files, got.issues, origin, ReleaseStatus::Candidate, parent)?;
        let fresh = !before.iter().any(|b| b.id == r.id);
        if fresh {
            let changes = repo.changes(s.commit.as_deref(), commit, &s.subdir);
            if !changes.is_empty() {
                r.note = changes.join("\n");
                self.db().update_release(&r)?;
            }
        }
        Ok((r, fresh))
    }

    /// Asks every remembered repository for changes. New content becomes a candidate, nothing more.
    pub fn check_sources(&self, only: Option<&[String]>) -> Result<Vec<CheckResult>> {
        let mut groups: BTreeMap<(String, Option<String>), Vec<Source>> = BTreeMap::new();
        for s in self.db().sources()? {
            if only.is_none_or(|o| o.contains(&s.skill)) {
                groups.entry((s.url.clone(), s.reference.clone())).or_default().push(s);
            }
        }
        let results: Vec<Vec<CheckResult>> = groups
            .into_par_iter()
            .map(|((url, reference), sources)| {
                let fetched = self.repo(&url).and_then(|r| r.fetch(reference.as_deref()).map(|c| (r, c)));
                sources.into_iter().map(|s| self.check_one(s, &fetched)).collect()
            })
            .collect();
        Ok(results.into_iter().flatten().collect())
    }

    fn check_one(&self, s: Source, fetched: &Result<(Repo, String)>) -> CheckResult {
        let skill = s.skill.clone();
        let outcome = match fetched {
            Err(e) => Err(e.clone()),
            Ok((_, commit)) if s.commit.as_ref() == Some(commit) => Ok((None, commit)),
            Ok((repo, commit)) => self.take(repo, &s, commit).map(|(r, fresh)| (fresh.then_some(r.id), commit)),
        };
        let (updated, result) = match outcome {
            Ok((release, commit)) => (
                Source { commit: Some(commit.clone()), error: None, ..s },
                CheckResult {
                    skill,
                    state: if release.is_some() { "new" } else { "current" }.into(),
                    release,
                    error: None,
                },
            ),
            Err(e) => (
                Source { error: Some(e.code.into()), ..s },
                CheckResult { skill, state: "failed".into(), release: None, error: Some(e.code.into()) },
            ),
        };
        let _ = self.db().set_source(&Source { checked_at: Some(now()), ..updated });
        result
    }

    /// Repositories recorded by `npx skills`, so update checks work without retyping addresses.
    pub(crate) fn known_source(&self, skill: &str) -> Option<Source> {
        let file = self.env.resolve("~/.agents/.skill-lock.json");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        let e = v["skills"].get(skill)?;
        let url = e["sourceUrl"].as_str().or(e["source"].as_str())?;
        let (url, ..) = parse_url(url).ok()?;
        let subdir = e["skillPath"].as_str()?.trim_end_matches("SKILL.md").trim_end_matches('/');
        Some(Source {
            skill: skill.into(),
            url,
            subdir: subdir.into(),
            reference: e["ref"].as_str().map(Into::into),
            commit: None,
            checked_at: None,
            error: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_addresses() {
        let ok = |t: &str| parse_url(t).unwrap();
        assert_eq!(ok("anthropics/skills").0, "https://github.com/anthropics/skills");
        let (url, branch, dir) = ok("https://github.com/a/b/tree/main/skills/pdf/");
        assert_eq!(
            (url.as_str(), branch.as_deref(), dir.as_deref()),
            ("https://github.com/a/b", Some("main"), Some("skills/pdf"))
        );
        assert_eq!(ok("https://github.com/a/b/blob/dev/x/SKILL.md").2.as_deref(), Some("x"));
        assert_eq!(ok("git@host.com:team/repo.git").0, "git@host.com:team/repo.git");
        for bad in ["", "--upload-pack=x", "ext::sh -c x", "http://plain.example/x", "a b/c", "word"] {
            assert_eq!(parse_url(bad).unwrap_err().code, "source.badUrl", "{bad}");
        }
    }

    #[test]
    fn credentials_in_addresses_are_not_repeated() {
        assert_eq!(redact("fatal: https://me:secret@host/x failed"), "fatal: https://host/x failed");
    }
}
