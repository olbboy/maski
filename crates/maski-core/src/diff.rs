//! Reading and comparing content, whether it is a stored release or a folder on disk.
use crate::bundle::{self, BundleFile, Limits};
use crate::error::{At, Error, Result};
use crate::library::Maski;
use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};
use std::path::{Path, PathBuf};
use ts_rs::TS;

const MAX_TEXT: u64 = 1024 * 1024;
const MAX_LINES: usize = 4000;

/// Exactly one of the two is set.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, optional_fields)]
pub struct ContentRef {
    pub release: Option<String>,
    /// Path of a scanned skill folder.
    pub path: Option<String>,
}

pub struct Content {
    pub files: Vec<BundleFile>,
    root: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileText {
    pub path: String,
    #[ts(type = "number")]
    pub size: u64,
    /// `None` when the file is binary or too large to show.
    pub text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FileChange {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiffLine {
    /// `+`, `-` or a space.
    pub kind: char,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileDiff {
    pub path: String,
    pub change: FileChange,
    pub added: u32,
    pub removed: u32,
    pub hunks: Vec<Vec<DiffLine>>,
    /// No line diff: the file is binary, a link, or too large.
    pub opaque: bool,
    pub truncated: bool,
}

impl Maski {
    pub fn content(&self, r: &ContentRef) -> Result<Content> {
        match (&r.release, &r.path) {
            (Some(id), None) => Ok(Content { files: self.db().release(id)?.files, root: None }),
            (None, Some(path)) => {
                // Only folders the scan found: this must not become a way to read any file on disk.
                if !self.inventory()?.placements.iter().any(|p| Path::new(&p.path) == Path::new(path)) {
                    return Err(Error::new("content.notScanned", path));
                }
                let b = bundle::read(path.as_ref(), Limits::default(), None)?;
                Ok(Content { files: b.files, root: Some(b.root) })
            }
            _ => Err(Error::new("content.badRef", "")),
        }
    }

    fn bytes_of(&self, c: &Content, f: &BundleFile) -> Result<Vec<u8>> {
        match (&f.link, &c.root) {
            (Some(target), _) => Ok(target.as_bytes().to_vec()),
            (None, Some(root)) => {
                let p = root.join(&f.path);
                std::fs::read(&p).at(&p)
            }
            (None, None) => self.objects.get(&f.sha256),
        }
    }

    fn text_of(&self, c: &Content, f: &BundleFile) -> Result<Option<String>> {
        if f.size > MAX_TEXT {
            return Ok(None);
        }
        Ok(String::from_utf8(self.bytes_of(c, f)?).ok().filter(|t| !t.contains('\0')))
    }

    pub fn file_text(&self, r: &ContentRef, path: &str) -> Result<FileText> {
        let c = self.content(r)?;
        let f = c.files.iter().find(|f| f.path == path).ok_or_else(|| Error::new("release.noFile", path))?;
        Ok(FileText { path: f.path.clone(), size: f.size, text: self.text_of(&c, f)? })
    }

    pub fn diff(&self, old: &ContentRef, new: &ContentRef) -> Result<Vec<FileDiff>> {
        let (a, b) = (self.content(old)?, self.content(new)?);
        let mut paths: Vec<&str> = a.files.iter().chain(&b.files).map(|f| f.path.as_str()).collect();
        paths.sort_unstable();
        paths.dedup();
        // The instructions are what matters most, so they come first.
        paths.sort_by_key(|p| *p != "SKILL.md");
        let mut out = Vec::new();
        for path in paths {
            let (x, y) = (a.files.iter().find(|f| f.path == path), b.files.iter().find(|f| f.path == path));
            let change = match (x, y) {
                (Some(x), Some(y)) if x.sha256 == y.sha256 && x.link == y.link => continue,
                (Some(_), Some(_)) => FileChange::Modified,
                (None, _) => FileChange::Added,
                (_, None) => FileChange::Removed,
            };
            let side = |c: &Content, f: Option<&BundleFile>| match f {
                None => Ok(Some(String::new())),
                Some(f) if f.link.is_some() => Ok(None),
                Some(f) => self.text_of(c, f),
            };
            out.push(match (side(&a, x)?, side(&b, y)?) {
                (Some(x), Some(y)) => lines(path, change, &x, &y),
                _ => FileDiff {
                    path: path.into(),
                    change,
                    added: 0,
                    removed: 0,
                    hunks: vec![],
                    opaque: true,
                    truncated: false,
                },
            });
        }
        Ok(out)
    }
}

fn lines(path: &str, change: FileChange, old: &str, new: &str) -> FileDiff {
    let d = TextDiff::configure().timeout(std::time::Duration::from_secs(2)).diff_lines(old, new);
    let mut out = FileDiff {
        path: path.into(),
        change,
        added: 0,
        removed: 0,
        hunks: Vec::new(),
        opaque: false,
        truncated: false,
    };
    let mut shown = 0;
    for group in d.grouped_ops(3) {
        let mut hunk = Vec::new();
        for c in group.iter().flat_map(|op| d.iter_changes(op)) {
            let kind = match c.tag() {
                ChangeTag::Insert => '+',
                ChangeTag::Delete => '-',
                ChangeTag::Equal => ' ',
            };
            out.added += u32::from(kind == '+');
            out.removed += u32::from(kind == '-');
            shown += 1;
            if shown > MAX_LINES {
                out.truncated = true;
                continue;
            }
            hunk.push(DiffLine {
                kind,
                old: c.old_index().map(|i| i as u32 + 1),
                new: c.new_index().map(|i| i as u32 + 1),
                text: c.value().trim_end_matches(['\n', '\r']).into(),
            });
        }
        if !hunk.is_empty() {
            out.hunks.push(hunk);
        }
    }
    out
}
