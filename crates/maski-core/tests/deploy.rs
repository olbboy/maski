//! What a person relies on when they press Deploy or Roll back.
mod common;
use common::{Machine, codes, open, read, skill, tree};
use maski_core::deploy::{DeploymentState, Severity};
use maski_core::library::{NewAttestation, ReleaseEdit};
use maski_core::model::{ReleaseStatus, Verdict};

const G: &str = "global";

#[test]
fn a_tested_release_deploys_without_a_reason_and_planning_writes_nothing() {
    let m = Machine::new();
    let r = m.release("one");
    m.tested(&r, "claude");
    let change = [m.change("claude", G, Some(&r))];
    let before = tree(m.dir.path().join("home").as_path());
    let plan = m.maski.plan(&change).unwrap();
    assert_eq!(tree(m.dir.path().join("home").as_path()), before);
    assert!(!plan.needs_reason && !plan.blocked, "{:?}", plan.items[0].notices);
    let d = m.maski.deploy(&change, &plan.token, None).unwrap();
    assert_eq!(d.state, DeploymentState::Done);
    assert_eq!(read(&m.home(".claude/skills/demo/SKILL.md")), skill("Use when testing", "one"));
    assert!(!m.home(".claude/.maski-tmp").exists());
}

#[test]
fn an_untested_release_needs_a_typed_reason() {
    let m = Machine::new();
    let r = m.release("one");
    m.tested(&r, "codex");
    let change = [m.change("claude", G, Some(&r))];
    let plan = m.maski.plan(&change).unwrap();
    assert_eq!(codes(&plan), ["notTested"]);
    assert!(plan.needs_reason);
    assert_eq!(m.maski.deploy(&change, &plan.token, Some("  ")).unwrap_err().code, "plan.needsReason");
    let d = m.maski.deploy(&change, &plan.token, Some("chạy thử tay rồi")).unwrap();
    assert_eq!(d.reason.as_deref(), Some("chạy thử tay rồi"));
}

#[test]
fn the_latest_verdict_counts() {
    let m = Machine::new();
    let r = m.release("one");
    m.tested(&r, "claude");
    m.maski.attest(NewAttestation::new(&r.id, "claude", Verdict::Fail)).unwrap();
    assert_eq!(codes(&m.maski.plan(&[m.change("claude", G, Some(&r))]).unwrap()), ["testFailed"]);
}

#[test]
fn an_edit_made_after_review_stops_the_deployment() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    let change = [m.change("claude", G, Some(&two))];
    let plan = m.maski.plan(&change).unwrap();
    let file = m.home(".claude/skills/demo/SKILL.md");
    m.write(&file, "edited meanwhile");
    assert_eq!(m.maski.deploy(&change, &plan.token, Some("x")).unwrap_err().code, "plan.stale");
    assert_eq!(read(&file), "edited meanwhile");
}

#[test]
fn local_edits_are_kept_as_a_version_and_come_back_on_rollback() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    let file = m.home(".claude/skills/demo/SKILL.md");
    m.write(&file, &skill("Use when testing", "my own tweak"));
    let change = [m.change("claude", G, Some(&two))];
    m.maski.rescan().unwrap();
    let plan = m.maski.plan(&change).unwrap();
    let edits = plan.items[0].notices.iter().find(|n| n.code == "localEdits").unwrap();
    assert_eq!(edits.severity, Severity::Confirm);
    let d = m.maski.deploy(&change, &plan.token, Some("x")).unwrap();
    assert_eq!(read(&file), skill("Use when testing", "two"));
    m.maski.rollback(&d.id, None).unwrap();
    assert_eq!(read(&file), skill("Use when testing", "my own tweak"));
}

#[test]
fn rollback_refuses_when_the_folder_changed_since() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    let d = m.deploy(&[m.change("claude", G, Some(&two))]).unwrap();
    let file = m.home(".claude/skills/demo/SKILL.md");
    m.write(&file, "newer work");
    assert_eq!(m.maski.rollback(&d.id, None).unwrap_err().code, "rollback.changedSince");
    assert_eq!(read(&file), "newer work");
}

#[test]
fn rolling_back_a_first_install_removes_the_folder_and_cannot_run_twice() {
    let m = Machine::new();
    let one = m.release("one");
    let d = m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    let undo = m.maski.rollback(&d.id, None).unwrap();
    assert_eq!((undo.kind.as_str(), undo.undoes.as_deref()), ("rollback", Some(d.id.as_str())));
    assert!(!m.home(".claude/skills/demo").exists());
    assert_eq!(m.maski.rollback(&d.id, None).unwrap_err().code, "rollback.alreadyUndone");
}

#[test]
fn one_project_can_run_a_different_version_per_agent() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    let p = m.project.clone();
    m.deploy(&[m.change("claude", &p, Some(&one)), m.change("codex", &p, Some(&two))]).unwrap();
    assert_eq!(read(&m.site(".claude/skills/demo/SKILL.md")), skill("Use when testing", "one"));
    assert_eq!(read(&m.site(".codex/skills/demo/SKILL.md")), skill("Use when testing", "two"));
}

#[test]
fn a_copy_the_agent_would_ignore_is_called_out() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    m.tested(&two, "claude");
    m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    // Claude Code prefers the personal folder over the project one.
    m.maski.rescan().unwrap();
    let plan = m.maski.plan(&[m.change("claude", &m.project, Some(&two))]).unwrap();
    assert_eq!(codes(&plan), ["shadowedBy"]);
}

#[test]
fn a_linked_folder_is_replaced_without_touching_what_it_points_to() {
    let m = Machine::new();
    let one = m.release("one");
    let shared = m.home(".agents/skills/demo");
    m.write(&shared.join("SKILL.md"), &skill("Use when testing", "shared copy"));
    std::fs::create_dir_all(m.home(".claude/skills")).unwrap();
    common::link_folder("../../.agents/skills/demo", &m.home(".claude/skills/demo"));
    let d = m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    assert_eq!(read(&m.home(".claude/skills/demo/SKILL.md")), skill("Use when testing", "one"));
    assert_eq!(read(&shared.join("SKILL.md")), skill("Use when testing", "shared copy"));
    m.maski.rollback(&d.id, None).unwrap();
    let link = std::fs::read_link(m.home(".claude/skills/demo")).unwrap();
    assert_eq!(link, std::path::Path::new("../../.agents/skills/demo"));
}

#[test]
fn generated_content_is_put_back_by_rollback() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    m.write(&m.home(".claude/skills/demo/node_modules/dep/index.js"), "module");
    let before = tree(&m.home(".claude/skills"));
    let d = m.deploy(&[m.change("claude", G, Some(&two))]).unwrap();
    assert!(!m.home(".claude/skills/demo/node_modules").exists());
    m.maski.rollback(&d.id, None).unwrap();
    assert_eq!(tree(&m.home(".claude/skills")), before);
}

#[test]
fn a_failure_halfway_puts_every_folder_back() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    m.deploy(&[m.change("claude", G, Some(&one)), m.change("codex", G, Some(&one))]).unwrap();
    let before = tree(m.dir.path().join("home").as_path());
    let both = [m.change("claude", G, Some(&two)), m.change("codex", G, Some(&two))];
    // The second folder cannot be renamed out of a read-only parent.
    #[cfg(unix)]
    let result = {
        use std::os::unix::fs::PermissionsExt;
        let locked = m.home(".codex/skills");
        let mode = |m| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o555);
        let result = m.deploy(&both);
        mode(0o755);
        result
    };
    // Windows refuses to move a folder while a program holds a file in it.
    #[cfg(windows)]
    let result = {
        let _held = std::fs::File::open(m.home(".codex/skills/demo/SKILL.md")).unwrap();
        m.deploy(&both)
    };
    assert_eq!(result.unwrap_err().code, "io.denied");
    assert_eq!(tree(m.dir.path().join("home").as_path()), before);
    assert_eq!(m.maski.deployments().unwrap()[0].state, DeploymentState::Reversed);
}

/// Rebuilds what the disk and journal look like if the power went out after the switch.
#[test]
fn an_interrupted_deployment_is_undone_on_the_next_launch() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    let before = tree(&m.home(".claude/skills"));
    let d = m.deploy(&[m.change("claude", G, Some(&two))]).unwrap();
    let scratch = std::path::PathBuf::from(&d.items[0].scratch);
    m.write(&scratch.join("previous/SKILL.md"), &skill("Use when testing", "one"));
    let Machine { dir, maski, .. } = m;
    drop(maski);
    let db = rusqlite::Connection::open(dir.path().join("data/maski.db")).unwrap();
    db.execute("UPDATE deployments SET state = '\"running\"' WHERE id = ?", [&d.id]).unwrap();
    db.execute("UPDATE deployment_items SET step = 'moving' WHERE deployment = ?", [&d.id]).unwrap();
    drop(db);
    let again = open(dir.path());
    assert_eq!(tree(&dir.path().join("home/.claude/skills")), before);
    assert_eq!(again.deployment(&d.id).unwrap().state, DeploymentState::Reversed);
    assert!(!scratch.exists());
}

#[test]
fn outside_content_must_be_reviewed_first() {
    let m = Machine::new();
    let r = m.release("one");
    let status = |s| m.maski.edit_release(&r.id, ReleaseEdit { status: Some(s), ..Default::default() }).unwrap();
    status(ReleaseStatus::Candidate);
    let change = [m.change("claude", G, Some(&r))];
    let plan = m.maski.plan(&change).unwrap();
    assert!(plan.blocked && codes(&plan).contains(&"notReviewed"));
    assert_eq!(m.maski.deploy(&change, &plan.token, Some("x")).unwrap_err().code, "plan.blocked");
}

#[test]
fn the_same_folder_cannot_be_written_twice_in_one_plan() {
    let m = Machine::new();
    let (one, two) = (m.release("one"), m.release("two"));
    // Antigravity has no project folder of its own, so both changes land in `.agents/skills`.
    let p = m.project.clone();
    let plan = m.maski.plan(&[m.change("antigravity", &p, Some(&one)), m.change("shared", &p, Some(&two))]).unwrap();
    assert!(plan.blocked && codes(&plan).contains(&"sameFolderTwice"));
}

#[test]
fn removing_a_skill_can_be_rolled_back() {
    let m = Machine::new();
    let one = m.release("one");
    m.deploy(&[m.change("claude", G, Some(&one))]).unwrap();
    let before = tree(&m.home(".claude/skills"));
    let d = m.deploy(&[m.change("claude", G, None)]).unwrap();
    assert!(!m.home(".claude/skills/demo").exists());
    m.maski.rollback(&d.id, None).unwrap();
    assert_eq!(tree(&m.home(".claude/skills")), before);
}

/// Power went out after the switch, then someone wrote into the folder before Maski opened again.
fn stuck() -> (Machine, std::path::PathBuf, maski_core::deploy::Deployment) {
    let m = Machine::new();
    let (a, b) = (m.release("one"), m.release("two"));
    m.deploy(&[m.change("claude", "global", Some(&a))]).unwrap();
    let d = m.deploy(&[m.change("claude", "global", Some(&b))]).unwrap();
    let folder = m.home(".claude/skills/demo");
    let backup = std::path::Path::new(&d.items[0].scratch).join("previous");
    m.write(&backup.join("SKILL.md"), &skill("Use when testing", "one"));
    m.write(&folder.join("SKILL.md"), "someone else");
    let db = rusqlite::Connection::open(m.dir.path().join("data/maski.db")).unwrap();
    db.execute("UPDATE deployments SET state = '\"running\"' WHERE id = ?", [&d.id]).unwrap();
    db.execute("UPDATE deployment_items SET step = 'moved' WHERE deployment = ?", [&d.id]).unwrap();
    drop(db);
    m.maski.recover().unwrap();
    let d = m.maski.deployment(&d.id).unwrap();
    assert_eq!(d.state, DeploymentState::NeedsAttention);
    (m, folder, d)
}

#[test]
fn a_stuck_deployment_can_be_put_back_once_the_folder_is_out_of_the_way() {
    let (m, folder, d) = stuck();
    assert_eq!(m.maski.retry_restore(&d.id).unwrap_err().code, "deploy.needsAttention");
    assert_eq!(std::fs::read_to_string(folder.join("SKILL.md")).unwrap(), "someone else");
    std::fs::rename(&folder, m.home("aside")).unwrap();
    assert_eq!(m.maski.retry_restore(&d.id).unwrap().state, DeploymentState::Reversed);
    assert!(std::fs::read_to_string(folder.join("SKILL.md")).unwrap().contains("one"));
}

#[test]
fn a_stuck_deployment_settled_by_hand_keeps_every_file() {
    let (m, folder, d) = stuck();
    assert_eq!(m.maski.settle(&d.id).unwrap().state, DeploymentState::Settled);
    assert_eq!(std::fs::read_to_string(folder.join("SKILL.md")).unwrap(), "someone else");
    assert!(std::path::Path::new(&d.items[0].scratch).join("previous/SKILL.md").exists());
    assert!(m.maski.overview().unwrap().stuck.is_empty());
    assert_eq!(m.maski.settle(&d.id).unwrap_err().code, "deploy.notStuck");
}
