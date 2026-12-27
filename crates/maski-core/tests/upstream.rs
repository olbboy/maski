//! Versions that come from someone else's repository.
mod common;
use common::{Machine, Upstream, codes, read, skill};
use maski_core::diff::ContentRef;
use maski_core::library::ReleaseEdit;
use maski_core::merge::{MergeState, Resolution};
use maski_core::model::{Release, ReleaseStatus};
use maski_core::views::DriftAction;
use std::collections::HashMap;

const G: &str = "global";
const TEXT: &str = "a\nb\nc\nd\ne\nf\ng\nh";

fn demo(body: &str) -> String {
    skill("Use when testing", body)
}

fn status(m: &Machine, id: &str, s: ReleaseStatus) {
    let edit = ReleaseEdit { status: Some(s), ..serde_json::from_str("{}").unwrap() };
    m.maski.edit_release(id, edit).unwrap();
}

fn release(m: &Machine, id: &str) -> Release {
    m.maski.skill("demo").unwrap().releases.into_iter().find(|r| r.id == id).unwrap()
}

fn text(m: &Machine, id: &str) -> String {
    let of = ContentRef { release: Some(id.into()), path: None };
    m.maski.file_text(&of, "SKILL.md").unwrap().text.unwrap()
}

/// One imported and accepted release of `demo`.
fn imported(m: &Machine) -> (Upstream, String) {
    let u = Upstream::new(m);
    u.commit(
        &[("skills/demo/SKILL.md", &demo(TEXT)), ("skills/other/SKILL.md", &demo("x")), ("NOTASKILL.md", "")],
        "first",
    );
    let r = m.maski.import_source(&u.url(), None, &["skills/demo".into()]).unwrap().remove(0);
    status(m, &r.id, ReleaseStatus::Ready);
    (u, r.id)
}

#[test]
fn a_repository_is_listed_and_imported_as_something_to_review() {
    let m = Machine::new();
    let u = Upstream::new(&m);
    u.commit(&[("skills/demo/SKILL.md", &demo("x")), ("skills/demo/run.sh", "echo hi"), ("NOTASKILL.md", "")], "first");
    let l = m.maski.browse_source(&u.url(), None).unwrap();
    assert_eq!(l.skills.iter().map(|s| (s.name.as_str(), s.known)).collect::<Vec<_>>(), [("demo", false)]);
    let r = m.maski.import_source(&u.url(), None, &["skills/demo".into()]).unwrap().remove(0);
    assert_eq!((r.status, r.files.len()), (ReleaseStatus::Candidate, 2));
    let plan = m.maski.plan(&[m.change("claude", G, Some(&r))]).unwrap();
    assert!(plan.blocked && codes(&plan).contains(&"notReviewed"));
}

#[test]
fn an_upstream_change_arrives_once_and_a_rejected_one_stays_away() {
    let m = Machine::new();
    let (u, first) = imported(&m);
    assert_eq!(m.maski.check_sources(None).unwrap()[0].state, "current");
    u.commit(&[("skills/demo/SKILL.md", &demo("changed"))], "Đổi cách chạy");
    let c = m.maski.check_sources(None).unwrap().remove(0);
    assert_eq!(c.state, "new");
    let r = release(&m, c.release.as_ref().unwrap());
    assert_eq!(
        (r.status, r.parent.as_deref(), r.note.as_str()),
        (ReleaseStatus::Candidate, Some(first.as_str()), "Đổi cách chạy")
    );
    status(&m, &r.id, ReleaseStatus::Rejected);
    u.commit(&[("README.md", "unrelated")], "docs");
    assert_eq!(m.maski.check_sources(None).unwrap()[0].state, "current");
    assert_eq!(release(&m, &r.id).status, ReleaseStatus::Rejected);
}

#[test]
fn checking_never_changes_what_is_deployed() {
    let m = Machine::new();
    let (u, first) = imported(&m);
    let r = release(&m, &first);
    m.deploy(&[m.change("claude", G, Some(&r))]).unwrap();
    u.commit(&[("skills/demo/SKILL.md", &demo("changed"))], "second");
    m.maski.check_sources(None).unwrap();
    assert_eq!(read(&m.home(".claude/skills/demo/SKILL.md")), demo(TEXT));
}

#[test]
fn a_missing_repository_is_reported_per_skill() {
    let m = Machine::new();
    let (u, _) = imported(&m);
    std::fs::remove_dir_all(&u.0).unwrap();
    let c = m.maski.check_sources(None).unwrap().remove(0);
    assert_eq!((c.state.as_str(), c.error.as_deref()), ("failed", Some("source.notFound")));
}

/// The user edited one line; upstream edited another line.
fn diverged(m: &Machine, mine: &str, theirs: &str) -> (String, String) {
    let (u, first) = imported(m);
    m.deploy(&[m.change("claude", G, Some(&release(m, &first)))]).unwrap();
    m.write(&m.home(".claude/skills/demo/SKILL.md"), &demo(mine));
    m.maski.resolve_drift("demo", "claude", G, DriftAction::Adopt, "").unwrap();
    let mine = m.maski.skill("demo").unwrap().row.latest.unwrap();
    u.commit(&[("skills/demo/SKILL.md", &demo(theirs))], "second");
    let theirs = m.maski.check_sources(None).unwrap().remove(0).release.unwrap();
    (mine.id, theirs)
}

#[test]
fn separate_edits_combine_into_a_new_version() {
    let m = Machine::new();
    let (mine, theirs) = diverged(&m, &TEXT.replace('a', "MINE"), &TEXT.replace('h', "THEIRS"));
    let p = m.maski.merge_preview(&mine, &theirs).unwrap();
    assert!(p.base.is_some());
    assert_eq!(p.files[0].state, MergeState::Combined);
    let r = m.maski.merge_save(&mine, &theirs, &HashMap::new(), "").unwrap();
    let text = text(&m, &r.id);
    assert!(text.contains("MINE") && text.contains("THEIRS"));
    assert_eq!((r.parent, r.origin.merged_from), (Some(mine), Some(theirs)));
}

#[test]
fn a_real_conflict_must_be_settled_by_hand() {
    let m = Machine::new();
    let (mine, theirs) = diverged(&m, &TEXT.replace('d', "MINE"), &TEXT.replace('d', "THEIRS"));
    let p = m.maski.merge_preview(&mine, &theirs).unwrap();
    assert_eq!(p.files[0].state, MergeState::Conflict);
    let save = |r: HashMap<String, Resolution>| m.maski.merge_save(&mine, &theirs, &r, "");
    assert_eq!(save(HashMap::new()).unwrap_err().code, "merge.unresolved");
    let markers = p.files[0].text.clone().unwrap();
    let with = |r| HashMap::from([("SKILL.md".to_string(), r)]);
    assert_eq!(save(with(Resolution::Text(markers))).unwrap_err().code, "merge.markersLeft");
    let r = save(with(Resolution::Text(demo("settled")))).unwrap();
    assert_eq!(text(&m, &r.id), demo("settled"));
}

#[test]
fn a_lock_file_rebuilds_the_same_content_on_another_machine() {
    let (a, b) = (Machine::new(), Machine::new());
    let (_u, id) = imported(&a);
    let r = release(&a, &id);
    a.deploy(&[a.change("claude", &a.project, Some(&r))]).unwrap();
    let lock = a.maski.export_lock(&a.project).unwrap();
    std::fs::copy(lock, b.site("maski.lock.json")).unwrap();
    let got = b.maski.import_lock(&b.project).unwrap();
    assert!(got.missing.is_empty(), "{:?}", got.missing);
    assert_eq!(got.to_review, ["demo"]);
    let there = release(&b, got.changes[0].release.as_ref().unwrap());
    assert_eq!((there.digest, there.status), (r.digest, ReleaseStatus::Candidate));
}

#[test]
fn a_lock_file_cannot_point_outside_the_skills_folder() {
    let m = Machine::new();
    m.write(&m.site("maski.lock.json"), r#"{"version":1,"skills":{"../../x":{"agents":{"claude":"d"}}}}"#);
    assert!(m.maski.import_lock(&m.project).is_err());
}

#[test]
fn keeping_every_local_file_refuses_the_upstream_version() {
    let m = Machine::new();
    let mine = m.release("mine");
    let src = m.dir.path().join("src/theirs");
    m.write(&src.join("SKILL.md"), &common::skill("Use when testing", "theirs"));
    let theirs = m.maski.import_folder("demo", &src, Default::default(), ReleaseStatus::Candidate).unwrap();
    let all_mine = HashMap::from([("SKILL.md".to_string(), Resolution::Mine)]);
    assert_eq!(m.maski.merge_save(&mine.id, &theirs.id, &all_mine, "").unwrap().id, mine.id);
    let after = m.maski.skill("demo").unwrap().releases;
    assert_eq!(after.iter().find(|r| r.id == theirs.id).unwrap().status, ReleaseStatus::Rejected);
}
