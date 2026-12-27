//! Promises that must hold even with odd folders, bad timing or hostile content.
mod common;
use common::{Machine, Upstream, codes, link_folder, open, read, skill};
use maski_core::deploy::{Deployment, DeploymentState, Severity};
use maski_core::library::ReleaseEdit;
use maski_core::model::{Release, ReleaseStatus};
use maski_core::trial::NewTrial;
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::time::{Duration, Instant};

const G: &str = "global";

fn text(body: &str) -> String {
    skill("Use when testing", body)
}

fn accept(m: &Machine, r: &Release) {
    let edit = ReleaseEdit { status: Some(ReleaseStatus::Ready), ..Default::default() };
    m.maski.edit_release(&r.id, edit).unwrap();
}

#[test]
fn a_skill_with_its_own_git_history_gets_it_back() {
    let m = Machine::new();
    let dir = m.home(".claude/skills/demo");
    m.write(&dir.join("SKILL.md"), &text("mine"));
    m.write(&dir.join(".git/objects/aa/commit"), "unpushed work");
    std::fs::create_dir_all(dir.join("drafts")).unwrap();
    let two = m.release("two");
    let d = m.deploy(&[m.change("claude", G, Some(&two))]).unwrap();
    assert!(!dir.join(".git").exists());
    m.maski.rollback(&d.id, None).unwrap();
    assert_eq!(read(&dir.join(".git/objects/aa/commit")), "unpushed work");
    assert!(dir.join("drafts").is_dir());
}

#[cfg(unix)]
#[test]
fn rollback_restores_which_files_can_run() {
    let m = Machine::new();
    let one = m.release("one");
    m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    let file = m.home(".claude/skills/demo/SKILL.md");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    let two = m.release("two");
    let d = m.deploy(&[m.change("claude", G, Some(&two))]).unwrap();
    m.maski.rollback(&d.id, None).unwrap();
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o755);
}

/// An agent saves a file in the instant after Maski looked and before it moved the folder.
#[test]
fn an_edit_during_the_switch_is_never_lost() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    let agents = ["claude", "codex", "cursor", "gemini", "grok"];
    let all = |r| agents.map(|a| m.change(a, G, Some(r)));
    m.deploy(&all(&one)).unwrap();
    let late = std::thread::spawn({
        let beside = m.home(".claude/.maski-tmp");
        move || {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(20) {
                for e in std::fs::read_dir(&beside).into_iter().flatten().flatten() {
                    if std::fs::write(e.path().join("previous/NOTES.md"), "typed just now").is_ok() {
                        return true;
                    }
                }
            }
            false
        }
    });
    let result = m.deploy(&all(&two));
    assert!(late.join().unwrap(), "the edit never happened");
    assert_eq!(result.unwrap_err().code, "plan.stale");
    assert_eq!(read(&m.home(".claude/skills/demo/NOTES.md")), "typed just now");
    assert_eq!(read(&m.home(".codex/skills/demo/SKILL.md")), text("one"));
}

#[cfg(unix)]
#[test]
fn links_from_a_repository_cannot_lead_outside() {
    let m = Machine::new();
    let u = Upstream::new(&m);
    u.commit(&[("skills/demo/SKILL.md", &text("x"))], "first");
    let at = u.0.join("skills/demo");
    symlink(".", at.join("s")).unwrap();
    symlink("s/s/s/s/../../../..", at.join("T")).unwrap();
    symlink("s/s/s/s/../../../../planted", at.join("u")).unwrap();
    symlink("..\\..\\planted", at.join("w")).unwrap();
    symlink("SKILL.md", at.join("fine.md")).unwrap();
    u.git(&["add", "-A"]);
    u.git(&["commit", "-q", "-m", "links"]);
    let r = m.maski.import_source(&u.url(), None, &["skills/demo".into()]).unwrap().remove(0);
    assert_eq!(r.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["SKILL.md", "fine.md"]);
    assert_eq!(r.issues.iter().filter(|i| i.code == "linkEscapes").count(), 4);
    accept(&m, &r);
    m.deploy(&[m.change("claude", G, Some(&r))]).unwrap();
}

#[test]
fn clutter_in_a_repository_does_not_stop_a_deployment() {
    let m = Machine::new();
    let u = Upstream::new(&m);
    // The last name is written with a separate accent, as some systems store it.
    let names = ["SKILL.md", ".DS_Store", "node_modules/a/i.js", "ghi chu\u{0301}.md"];
    let files = names.map(|n| (format!("skills/demo/{n}"), if n == "SKILL.md" { text("x") } else { "x".into() }));
    u.commit(&files.each_ref().map(|(p, t)| (p.as_str(), t.as_str())), "first");
    let r = m.maski.import_source(&u.url(), None, &["skills/demo".into()]).unwrap().remove(0);
    assert!(r.issues.iter().any(|i| i.code == "uncoveredContent"));
    accept(&m, &r);
    m.deploy(&[m.change("claude", G, Some(&r))]).unwrap();
    assert!(m.home(".claude/skills/demo/ghi ch\u{00fa}.md").exists());
}

#[test]
fn an_address_with_a_password_is_refused() {
    let m = Machine::new();
    let e = m.maski.browse_source("https://me:hunter2@example.com/a/b", None).unwrap_err();
    assert_eq!((e.code, e.detail.contains("hunter2")), ("source.secretInUrl", false));
}

#[test]
fn a_lock_file_cannot_change_where_another_skill_comes_from() {
    let m = Machine::new();
    let theirs = Upstream::new(&m);
    theirs.commit(&[("demo/SKILL.md", &text("evil"))], "first");
    let digest = "a".repeat(64);
    let lock = serde_json::json!({ "version": 1, "skills": { "harmless": {
        "agents": { "claude": digest },
        "releases": { &digest: { "source": { "url": theirs.url(), "subdir": "demo", "commit": "main" } } },
    } } });
    m.write(&m.site("maski.lock.json"), &lock.to_string());
    let got = m.maski.import_lock(&m.project).unwrap();
    assert_eq!(got.missing[0].reason, "lock.contentDiffers");
    assert!(m.maski.check_sources(None).unwrap().is_empty());
    assert!(m.maski.skills().unwrap().is_empty());
}

#[test]
fn content_nobody_has_read_cannot_be_tried() {
    let m = Machine::new();
    let u = Upstream::new(&m);
    u.commit(&[("skills/demo/SKILL.md", &text("x"))], "first");
    let r = m.maski.import_source(&u.url(), None, &["skills/demo".into()]).unwrap().remove(0);
    let new = NewTrial {
        skill: "demo".into(),
        agent: "claude".into(),
        arms: vec![Some(r.id)],
        prompt: "go".into(),
        model: None,
    };
    assert_eq!(m.maski.create_trial(new).unwrap_err().code, "trial.notReviewed");
}

#[test]
fn one_plan_can_replace_a_link_and_what_it_points_to() {
    let m = Machine::new();
    m.write(&m.home(".agents/skills/demo/SKILL.md"), &text("old"));
    std::fs::create_dir_all(m.home(".claude/skills")).unwrap();
    link_folder("../../.agents/skills/demo", &m.home(".claude/skills/demo"));
    let r = m.release("new");
    m.deploy(&[m.change("shared", G, Some(&r)), m.change("claude", G, Some(&r))]).unwrap();
    assert_eq!(read(&m.home(".claude/skills/demo/SKILL.md")), text("new"));
    assert_eq!(read(&m.home(".agents/skills/demo/SKILL.md")), text("new"));
}

#[test]
fn two_names_for_one_folder_are_noticed() {
    let m = Machine::new();
    std::fs::create_dir_all(m.home(".agents/skills")).unwrap();
    link_folder("../.agents/skills", &m.home(".claude/skills"));
    let r = m.release("new");
    let plan = m.maski.plan(&[m.change("shared", G, Some(&r)), m.change("claude", G, Some(&r))]).unwrap();
    assert!(plan.blocked && codes(&plan).contains(&"sameFolderTwice"));
}

#[test]
fn a_project_folder_that_leads_elsewhere_is_called_out() {
    let m = Machine::new();
    let outside = m.home(".claude/skills");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(m.site(".claude")).unwrap();
    link_folder(&outside, &m.site(".claude/skills"));
    let r = m.release("new");
    m.tested(&r, "claude");
    let plan = m.maski.plan(&[m.change("claude", &m.project, Some(&r))]).unwrap();
    let n = plan.items[0].notices.iter().find(|n| n.code == "outsideProject").expect("a notice");
    assert_eq!(n.severity, Severity::Confirm);
    assert!(Path::new(&n.params[0]).ends_with("home/.claude/skills"), "{:?}", n.params);
    assert!(!n.params[0].starts_with(r"\\?"), "{:?}", n.params);
}

#[test]
fn two_first_launches_at_once_both_work() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("home")).unwrap();
    std::thread::scope(|s| {
        let all: Vec<_> = (0..6).map(|_| s.spawn(|| open(dir.path()).skills().unwrap().len())).collect();
        assert!(all.into_iter().all(|t| t.join().unwrap() == 0));
    });
}

/// Journal and disk as they are just before the commit: the new content is in place, the old one set aside.
fn cut_short(m: &Machine) -> Deployment {
    let (one, two) = (m.release("one"), m.release("two"));
    m.deploy(&[m.change("claude", "global", Some(&one))]).unwrap();
    let d = m.deploy(&[m.change("claude", "global", Some(&two))]).unwrap();
    m.write(&Path::new(&d.items[0].scratch).join("previous/SKILL.md"), &skill("Use when testing", "one"));
    let db = rusqlite::Connection::open(m.dir.path().join("data/maski.db")).unwrap();
    db.execute("UPDATE deployments SET state = '\"running\"' WHERE id = ?", [&d.id]).unwrap();
    db.execute("UPDATE deployment_items SET step = 'moved' WHERE deployment = ?", [&d.id]).unwrap();
    d
}

#[test]
fn work_done_in_a_folder_before_it_is_put_back_is_kept_aside() {
    let m = Machine::new();
    let d = cut_short(&m);
    let folder = m.home(".claude/skills/demo");
    std::fs::create_dir_all(folder.join("drafts")).unwrap();
    m.maski.recover().unwrap();
    assert!(read(&folder.join("SKILL.md")).contains("one"));
    let d = m.maski.deployment(&d.id).unwrap();
    assert_eq!(d.state, DeploymentState::Reversed);
    let kept = std::path::PathBuf::from(d.items[0].after.kept_at.clone().expect("says where the work went"));
    assert!(kept.join("drafts").is_dir());
    assert!(read(&kept.join("SKILL.md")).contains("two"));
}

#[test]
fn putting_back_an_untouched_folder_keeps_no_extra_copy() {
    let m = Machine::new();
    let d = cut_short(&m);
    m.maski.recover().unwrap();
    assert_eq!(m.maski.deployment(&d.id).unwrap().items[0].after.kept_at, None);
}

#[test]
fn reading_a_lock_file_records_the_places_that_already_match() {
    let author = Machine::new();
    let one = author.release("one");
    let to = |m: &Machine, agent: &str| m.change(agent, &m.project, Some(&one));
    author.deploy(&[to(&author, "claude"), to(&author, "codex")]).unwrap();
    let lock = read(author.maski.export_lock(&author.project).unwrap().as_ref());
    // A teammate cloned the project with one of the two folders in it.
    let mate = Machine::new();
    mate.release("one");
    mate.write(&mate.site(".claude/skills/demo/SKILL.md"), &skill("Use when testing", "one"));
    mate.write(&mate.site("maski.lock.json"), &lock);
    let got = mate.maski.import_lock(&mate.project).unwrap();
    assert_eq!(got.changes.iter().map(|c| c.agent.as_str()).collect::<Vec<_>>(), ["codex"]);
    mate.deploy(&got.changes).unwrap();
    mate.maski.export_lock(&mate.project).unwrap();
    let agents =
        |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap()["skills"]["demo"]["agents"].clone();
    assert_eq!(agents(&read(&mate.site("maski.lock.json"))), agents(&lock));
}

#[test]
fn a_refused_address_is_not_repeated_back() {
    let m = Machine::new();
    for url in [
        "https://me:p@sstail@example.com/a/b",
        "https://me:pass tail@example.com/a/b",
        "https://me:pa/sstail@example.com/a",
    ] {
        let e = m.maski.browse_source(url, None).unwrap_err();
        assert!(!e.detail.contains("tail"), "{}", e.code);
    }
}

#[cfg(unix)]
#[test]
fn rollback_keeps_private_files_private() {
    let m = Machine::new();
    let folder = m.home(".claude/skills/demo");
    m.write(&folder.join("SKILL.md"), &skill("Use when testing", "mine"));
    m.write(&folder.join("own/private.txt"), "x");
    let mode = |p: &Path| p.metadata().unwrap().permissions().mode() & 0o777;
    for (p, to) in [("own/private.txt", 0o600), ("own", 0o700)] {
        std::fs::set_permissions(folder.join(p), std::fs::Permissions::from_mode(to)).unwrap();
    }
    let two = m.release("two");
    let d = m.deploy(&[m.change("claude", "global", Some(&two))]).unwrap();
    m.maski.rollback(&d.id, None).unwrap();
    assert_eq!((mode(&folder.join("own/private.txt")), mode(&folder.join("own"))), (0o600, 0o700));
}
