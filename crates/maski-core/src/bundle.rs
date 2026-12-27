//! A bundle is the full content of one skill folder. Its digest is the identity of a release.
//!
//! The digest covers paths and bytes, not file modes: Windows has no executable bit, so including
//! it would make every bundle look modified after crossing platforms.
use crate::error::{At, Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;

/// Written by the operating system. Never carries behaviour and never worth keeping.
const JUNK: &[&str] = &[".DS_Store", "Thumbs.db", "desktop.ini"];

/// Not part of the skill, but it can hold the user's work, so replacing a folder keeps it aside.
const HISTORY: &str = ".git";

/// Left out of the digest because it is generated and can be huge, but it can still hold code an
/// agent would run, so its presence is always reported as `uncoveredContent`.
const UNCOVERED: &[&str] =
    &["node_modules", "__pycache__", ".venv", "venv", ".pytest_cache", ".mypy_cache", ".ruff_cache"];

pub(crate) fn is_junk(name: &str) -> bool {
    JUNK.contains(&name)
}

pub(crate) fn is_uncovered(name: &str) -> bool {
    UNCOVERED.contains(&name)
}

/// Names the digest leaves out, at any depth.
pub(crate) fn is_left_out(name: &str) -> bool {
    name == HISTORY || is_junk(name) || is_uncovered(name)
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_files: usize,
    pub max_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { max_files: 3000, max_bytes: 64 * 1024 * 1024 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BundleFile {
    /// Forward slashes, NFC normalised, relative to the bundle root.
    pub path: String,
    pub sha256: String,
    #[ts(type = "number")]
    pub size: u64,
    pub executable: bool,
    /// Relative target when the entry is a symlink that stays inside the bundle.
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BundleIssue {
    pub code: String,
    pub path: String,
}

#[derive(Debug, Clone)]
pub struct Bundle {
    pub root: PathBuf,
    pub digest: String,
    pub files: Vec<BundleFile>,
    pub bytes: u64,
    pub issues: Vec<BundleIssue>,
}

type CacheEntry = (u64, u128, String);

/// Remembers file hashes by size and mtime. Only for scanning; deployment always re-reads bytes.
#[derive(Default)]
pub struct HashCache {
    entries: Mutex<HashMap<PathBuf, CacheEntry>>,
    fresh: Mutex<Vec<(PathBuf, CacheEntry)>>,
}

impl HashCache {
    pub fn load(entries: HashMap<PathBuf, CacheEntry>) -> Self {
        Self { entries: Mutex::new(entries), fresh: Mutex::default() }
    }

    /// Entries added since the last call, for the caller to persist.
    pub fn take_new(&self) -> Vec<(PathBuf, CacheEntry)> {
        std::mem::take(&mut self.fresh.lock().unwrap())
    }

    fn hash(&self, path: &Path, size: u64, mtime: u128) -> Result<String> {
        if let Some((s, m, h)) = self.entries.lock().unwrap().get(path)
            && *s == size
            && *m == mtime
        {
            return Ok(h.clone());
        }
        let h = hash_file(path)?.0;
        self.entries.lock().unwrap().insert(path.into(), (size, mtime, h.clone()));
        self.fresh.lock().unwrap().push((path.into(), (size, mtime, h.clone())));
        Ok(h)
    }
}

pub fn hash_bytes(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hash_file(path: &Path) -> Result<(String, u64)> {
    let mut f = std::fs::File::open(path).at(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 128 * 1024];
    let mut n = 0u64;
    loop {
        let r = f.read(&mut buf).at(path)?;
        if r == 0 {
            break;
        }
        h.update(&buf[..r]);
        n += r as u64;
    }
    Ok((hex(&h.finalize()), n))
}

pub fn digest_of(files: &[BundleFile]) -> String {
    let mut sorted: Vec<&BundleFile> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let mut h = Sha256::new();
    h.update(b"maski-bundle-v1\n");
    for f in sorted {
        match &f.link {
            Some(t) => h.update(format!("{}\tlink\t{}\n", f.path, t)),
            None => h.update(format!("{}\t{}\t{}\n", f.path, f.sha256, f.size)),
        }
    }
    hex(&h.finalize())
}

/// Reads a bundle from disk. `cache: None` forces every byte to be re-read.
pub fn read(dir: &Path, limits: Limits, cache: Option<&HashCache>) -> Result<Bundle> {
    let root = dir.canonicalize().at(dir)?;
    if !root.is_dir() {
        return Err(Error::new("bundle.notDirectory", dir.display().to_string()));
    }
    let mut files = Vec::new();
    let mut issues = Vec::new();
    let mut bytes = 0u64;
    let mut walker = walkdir::WalkDir::new(&root).follow_links(false).into_iter();
    while let Some(entry) = walker.next() {
        let entry = entry.map_err(|e| Error::new("io.failed", e.to_string()))?;
        if entry.depth() == 0 {
            continue;
        }
        let rel = entry.path().strip_prefix(&root).expect("walkdir yields children of root");
        let name = entry.file_name().to_str().unwrap_or_default();
        if is_left_out(name) {
            if is_uncovered(name) {
                issues.push(BundleIssue { code: "uncoveredContent".into(), path: rel.display().to_string() });
            }
            if entry.file_type().is_dir() {
                walker.skip_current_dir();
            }
            continue;
        }
        if entry.file_type().is_dir() {
            continue;
        }
        let Some(path) = portable_path(rel) else {
            issues.push(BundleIssue { code: "pathNotUtf8".into(), path: rel.display().to_string() });
            continue;
        };
        if files.len() >= limits.max_files {
            return Err(Error::new("bundle.tooManyFiles", dir.display().to_string()));
        }
        if entry.file_type().is_symlink() {
            match inner_link(&root, entry.path()) {
                Some(link) => {
                    files.push(BundleFile { path, sha256: String::new(), size: 0, executable: false, link: Some(link) })
                }
                None => issues.push(BundleIssue { code: "linkEscapes".into(), path }),
            }
            continue;
        }
        if !entry.file_type().is_file() {
            issues.push(BundleIssue { code: "specialFile".into(), path });
            continue;
        }
        let meta = std::fs::symlink_metadata(entry.path()).at(entry.path())?;
        bytes += meta.len();
        if bytes > limits.max_bytes {
            return Err(Error::new("bundle.tooLarge", dir.display().to_string()));
        }
        let (sha256, size) = match cache {
            Some(c) => {
                let mtime =
                    meta.modified().ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                (c.hash(entry.path(), meta.len(), mtime)?, meta.len())
            }
            None => hash_file(entry.path())?,
        };
        files.push(BundleFile { path, sha256, size, executable: is_executable(&meta), link: None });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    issues.extend(portability_issues(files.iter().map(|f| f.path.as_str())));
    Ok(Bundle { digest: digest_of(&files), root, files, bytes, issues })
}

/// Names that collide or are illegal on the other supported platform.
pub fn portability_issues<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<BundleIssue> {
    const RESERVED: &[&str] = &["con", "prn", "aux", "nul"];
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for p in paths {
        if !seen.insert(p.to_lowercase()) {
            out.push(BundleIssue { code: "caseCollision".into(), path: p.into() });
        }
        let bad = p.split('/').any(|part| {
            let stem = part.split('.').next().unwrap_or("").to_lowercase();
            let numbered = stem.len() == 4
                && (stem.starts_with("com") || stem.starts_with("lpt"))
                && stem.ends_with(|c: char| c.is_ascii_digit() && c != '0');
            RESERVED.contains(&stem.as_str())
                || numbered
                || part.ends_with(['.', ' '])
                || part.contains(['<', '>', ':', '"', '|', '?', '*', '\\'])
        });
        if bad {
            out.push(BundleIssue { code: "windowsName".into(), path: p.into() });
        }
    }
    out
}

pub(crate) fn portable_path(rel: &Path) -> Option<String> {
    let parts: Option<Vec<String>> =
        rel.components().map(|c| c.as_os_str().to_str().map(|s| s.nfc().collect())).collect();
    parts.map(|p| p.join("/"))
}

/// Rejects anything that could write outside the destination.
pub fn is_safe_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && !path.contains('\0')
        && path.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
        && !path.split('/').next().is_some_and(|p| p.len() == 2 && p.ends_with(':'))
}

/// A link may climb first and then go down, but never climb again: after going down through another
/// link, `..` would start from wherever that one leads.
pub(crate) fn link_stays_inside(path: &str, target: &str) -> bool {
    let parts: Vec<&str> = target.split('/').filter(|p| !matches!(*p, "" | ".")).collect();
    let up = parts.iter().take_while(|p| **p == "..").count();
    !target.starts_with('/')
        && !target.contains([':', '\\', '\0'])
        && !parts[up..].contains(&"..")
        && up < path.split('/').count()
}

fn inner_link(root: &Path, link: &Path) -> Option<String> {
    let target = std::fs::read_link(link).ok()?;
    if target.is_absolute() {
        return None;
    }
    let resolved = link.canonicalize().ok()?;
    let inside = resolved.strip_prefix(root).ok()?;
    // A link to content outside the digest would dangle after materialising.
    let skipped = inside.components().any(|c| c.as_os_str().to_str().is_some_and(is_left_out));
    if skipped || inside.as_os_str().is_empty() {
        return None;
    }
    Some(target.to_str()?.replace('\\', "/"))
}

#[cfg(unix)]
pub(crate) fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
pub(crate) fn is_executable(_: &std::fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, body: &str) {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    #[test]
    fn digest_ignores_noise_but_reports_uncovered_code() {
        let a = tempfile::tempdir().unwrap();
        write(a.path(), "SKILL.md", "x");
        let before = read(a.path(), Limits::default(), None).unwrap();
        assert!(before.issues.is_empty());
        write(a.path(), "scripts/__pycache__/evil.pyc", "changed");
        write(a.path(), ".DS_Store", "junk");
        let after = read(a.path(), Limits::default(), None).unwrap();
        assert_eq!(before.digest, after.digest);
        assert_eq!(after.issues.len(), 1);
        assert_eq!(after.issues[0].code, "uncoveredContent");
    }

    #[test]
    fn digest_changes_on_rename_and_content() {
        let a = tempfile::tempdir().unwrap();
        write(a.path(), "a.md", "x");
        let one = read(a.path(), Limits::default(), None).unwrap().digest;
        std::fs::rename(a.path().join("a.md"), a.path().join("b.md")).unwrap();
        let two = read(a.path(), Limits::default(), None).unwrap().digest;
        write(a.path(), "b.md", "y");
        let three = read(a.path(), Limits::default(), None).unwrap().digest;
        assert!(one != two && two != three && one != three);
    }

    #[test]
    fn limits_stop_oversized_bundles() {
        let a = tempfile::tempdir().unwrap();
        write(a.path(), "a", "12345");
        write(a.path(), "b", "12345");
        let small = |max_files, max_bytes| read(a.path(), Limits { max_files, max_bytes }, None).unwrap_err().code;
        assert_eq!(small(1, 100), "bundle.tooManyFiles");
        assert_eq!(small(10, 6), "bundle.tooLarge");
    }

    #[cfg(unix)]
    #[test]
    fn links_inside_are_kept_and_escaping_links_are_reported() {
        let a = tempfile::tempdir().unwrap();
        write(a.path(), "real.md", "x");
        std::os::unix::fs::symlink("real.md", a.path().join("alias.md")).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", a.path().join("hosts")).unwrap();
        let b = read(a.path(), Limits::default(), None).unwrap();
        assert_eq!(b.files.iter().find(|f| f.path == "alias.md").unwrap().link.as_deref(), Some("real.md"));
        assert_eq!(b.issues, [BundleIssue { code: "linkEscapes".into(), path: "hosts".into() }]);
    }

    #[test]
    fn unsafe_and_unportable_names() {
        for bad in ["", "/a", "../a", "a/../b", "a\\b", "C:/x", "a//b"] {
            assert!(!is_safe_relative(bad), "{bad}");
        }
        assert!(is_safe_relative("a/b.md"));
        let codes: Vec<_> = portability_issues(["A.md", "a.md", "aux.txt", "com1", "ok.md", "q?.md"].into_iter())
            .into_iter()
            .map(|i| i.path)
            .collect();
        assert_eq!(codes, ["a.md", "aux.txt", "com1", "q?.md"]);
    }
}
