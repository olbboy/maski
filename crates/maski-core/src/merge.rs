//! Bringing an upstream change into a version the user has edited.
//!
//! A merge only ever produces a new release. It never touches a deployed folder, and a file with
//! unresolved conflicts cannot be saved.
use crate::bundle::BundleFile;
use crate::error::{Error, Result};
use crate::library::Maski;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MergeState {
    /// Only the user's side changed it.
    Mine,
    /// Only upstream changed it.
    Theirs,
    /// Both changed it, in different places.
    Combined,
    /// Both changed the same lines, or the file cannot be merged as text.
    Conflict,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MergeFile {
    pub path: String,
    pub state: MergeState,
    /// Combined text. For a conflict it contains markers to edit.
    pub text: Option<String>,
    /// The file is gone on this side.
    pub mine_removed: bool,
    pub theirs_removed: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MergePreview {
    pub mine: String,
    pub theirs: String,
    /// Last version both sides came from. Without one, every difference is a conflict.
    pub base: Option<String>,
    pub files: Vec<MergeFile>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Resolution {
    Mine,
    Theirs,
    Text(String),
}

type Side<'a> = HashMap<&'a str, &'a BundleFile>;

impl Maski {
    fn common_base(&self, mine: &Release, theirs: &Release) -> Result<Option<Release>> {
        let all = self.db().releases_of(&mine.skill)?;
        let theirs = ancestors(&all, &theirs.id);
        let mine = ancestors(&all, &mine.id);
        Ok(all.into_iter().filter(|r| mine.contains(&r.id) && theirs.contains(&r.id)).max_by_key(|r| r.seq))
    }

    pub fn merge_preview(&self, mine: &str, theirs: &str) -> Result<MergePreview> {
        let (a, b) = (self.db().release(mine)?, self.db().release(theirs)?);
        if a.skill != b.skill || a.id == b.id {
            return Err(Error::new("merge.badPair", &b.id));
        }
        let base = self.common_base(&a, &b)?;
        let index = |r: &'_ Release| -> Vec<BundleFile> { r.files.clone() };
        let (af, bf, of) = (index(&a), index(&b), base.as_ref().map(index).unwrap_or_default());
        let map = |f: &'_ [BundleFile]| -> HashMap<String, BundleFile> {
            f.iter().map(|f| (f.path.clone(), f.clone())).collect()
        };
        let (am, bm, om) = (map(&af), map(&bf), map(&of));
        let paths: BTreeSet<&String> = am.keys().chain(bm.keys()).collect();
        let same = |x: Option<&BundleFile>, y: Option<&BundleFile>| match (x, y) {
            (Some(x), Some(y)) => x.sha256 == y.sha256 && x.link == y.link,
            (None, None) => true,
            _ => false,
        };
        let mut files = Vec::new();
        for path in paths {
            let (m, t, o) = (am.get(path), bm.get(path), om.get(path));
            if same(m, t) {
                continue;
            }
            let mut file = MergeFile {
                path: path.clone(),
                state: MergeState::Conflict,
                text: None,
                mine_removed: m.is_none(),
                theirs_removed: t.is_none(),
            };
            if base.is_some() && same(m, o) {
                file.state = MergeState::Theirs;
            } else if base.is_some() && same(t, o) {
                file.state = MergeState::Mine;
            } else if let (Some(m), Some(t)) = (self.merge_text(m)?, self.merge_text(t)?) {
                let old = self.merge_text(o)?.unwrap_or_default();
                match diffy::merge(&old, &m, &t) {
                    Ok(text) => (file.state, file.text) = (MergeState::Combined, Some(text)),
                    Err(text) => file.text = Some(text),
                }
            }
            files.push(file);
        }
        files.sort_by_key(|f| f.state != MergeState::Conflict);
        Ok(MergePreview { mine: a.id, theirs: b.id, base: base.map(|b| b.id), files })
    }

    fn merge_text(&self, f: Option<&BundleFile>) -> Result<Option<String>> {
        match f {
            Some(f) if f.link.is_none() && f.size < 1024 * 1024 => {
                Ok(String::from_utf8(self.objects.get(&f.sha256)?).ok().filter(|t| !t.contains('\0')))
            }
            _ => Ok(None),
        }
    }

    pub fn merge_save(
        &self,
        mine: &str,
        theirs: &str,
        resolutions: &HashMap<String, Resolution>,
        note: &str,
    ) -> Result<Release> {
        let preview = self.merge_preview(mine, theirs)?;
        let (a, b) = (self.db().release(mine)?, self.db().release(theirs)?);
        let (af, bf): (Side, Side) = (
            a.files.iter().map(|f| (f.path.as_str(), f)).collect(),
            b.files.iter().map(|f| (f.path.as_str(), f)).collect(),
        );
        let mut files: HashMap<String, (BundleFile, Vec<u8>)> = HashMap::new();
        for f in &a.files {
            files.insert(f.path.clone(), (f.clone(), self.file_of(&a.files, &f.path)?));
        }
        for m in &preview.files {
            let choice = match (resolutions.get(&m.path), m.state) {
                (Some(r), _) => r.clone(),
                (None, MergeState::Mine) => Resolution::Mine,
                (None, MergeState::Theirs) => Resolution::Theirs,
                (None, MergeState::Combined) => Resolution::Text(m.text.clone().expect("combined files have text")),
                (None, MergeState::Conflict) => return Err(Error::new("merge.unresolved", &m.path)),
            };
            match choice {
                Resolution::Mine => {}
                Resolution::Theirs => match bf.get(m.path.as_str()) {
                    Some(f) => {
                        files.insert(m.path.clone(), ((*f).clone(), self.file_of(&b.files, &m.path)?));
                    }
                    None => {
                        files.remove(&m.path);
                    }
                },
                Resolution::Text(text) => {
                    if text.lines().any(|l| l.starts_with("<<<<<<< ") || l.starts_with(">>>>>>> ")) {
                        return Err(Error::new("merge.markersLeft", &m.path));
                    }
                    let like = af.get(m.path.as_str()).or(bf.get(m.path.as_str())).expect("listed by one side");
                    files.insert(m.path.clone(), (BundleFile { link: None, ..(*like).clone() }, text.into_bytes()));
                }
            }
        }
        let origin = Origin { kind: "merge".into(), merged_from: Some(b.id.clone()), ..Origin::default() };
        // What neither side could store fully stays flagged on the result.
        let issues = a.issues.iter().chain(b.issues.iter().filter(|i| !a.issues.contains(i))).cloned().collect();
        let list = files.into_values().collect();
        let mut r = self.import_files(&a.skill, list, issues, origin, ReleaseStatus::Ready, Some(a.id.clone()))?;
        if r.id == a.id && b.status == ReleaseStatus::Candidate {
            // Nothing was taken from upstream, which is a refusal of that version.
            self.db().update_release(&Release { status: ReleaseStatus::Rejected, ..b.clone() })?;
        }
        if !note.trim().is_empty() {
            r.note = note.trim().into();
            self.db().update_release(&r)?;
        }
        Ok(r)
    }
}
