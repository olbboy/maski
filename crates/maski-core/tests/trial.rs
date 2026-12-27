//! Trying versions side by side with a stand-in for the agent's command.
#![cfg(unix)]
mod common;
use common::Machine;
use maski_core::trial::{ArmState, NewTrial, Trial};
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

fn fake_claude(m: &Machine, script: &str) {
    let p = m.dir.path().join("bin/claude");
    m.write(&p, &format!("#!/bin/sh\n{script}\n"));
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn new(m: &Machine, arms: Vec<Option<String>>) -> Trial {
    m.maski.rescan().unwrap();
    let new =
        NewTrial { skill: "demo".into(), agent: "claude".into(), arms, prompt: "go; $(touch x)".into(), model: None };
    m.maski.create_trial(new).unwrap()
}

fn finished(m: &Machine, id: &str) -> Trial {
    let start = Instant::now();
    loop {
        let t = m.maski.trial(id).unwrap();
        if t.arms.iter().all(|a| a.state != ArmState::Running) {
            return t;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "still running");
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[test]
fn each_version_runs_in_its_own_folder_with_the_exact_prompt() {
    let m = Machine::new();
    fake_claude(
        &m,
        r#"tail -n 1 .claude/skills/*/SKILL.md 2>/dev/null; echo done > result.txt; for a; do :; done; echo "[$a]""#,
    );
    let (one, two) = (m.release("one"), m.release("two"));
    let t = new(&m, vec![Some(one.id), Some(two.id), None]);
    assert!(t.arms.iter().all(|a| a.state == ArmState::Ready && a.output.is_empty()));
    m.maski.run_trial(&t.id).unwrap();
    let t = finished(&m, &t.id);
    let outputs: Vec<_> = t.arms.iter().map(|a| a.output.as_str()).collect();
    assert_eq!(outputs, ["one\n[go; $(touch x)]", "two\n[go; $(touch x)]", "[go; $(touch x)]"]);
    assert_eq!(t.arms[0].created, ["result.txt"]);
    m.maski.delete_trial(&t.id).unwrap();
    assert!(!std::path::Path::new(&t.arms[0].folder).exists());
}

#[test]
fn an_installed_copy_cannot_shadow_the_version_under_test() {
    let m = Machine::new();
    let r = m.release("one");
    m.deploy(&[m.change("claude", "global", Some(&r))]).unwrap();
    let t = new(&m, vec![Some(r.id)]);
    assert_eq!(t.alias, "demo-trial");
    let text = std::fs::read_to_string(format!("{}/.claude/skills/demo-trial/SKILL.md", t.arms[0].folder)).unwrap();
    assert!(text.contains("name: demo-trial\n"));
}

#[test]
fn a_failure_and_a_cancelled_run_are_told_apart() {
    let m = Machine::new();
    fake_claude(&m, "echo broken >&2; exit 2");
    let r = m.release("one");
    let t = new(&m, vec![Some(r.id.clone())]);
    m.maski.run_trial(&t.id).unwrap();
    let t = finished(&m, &t.id);
    assert_eq!((t.arms[0].state, t.arms[0].error.as_deref()), (ArmState::Failed, Some("broken")));
    fake_claude(&m, "sleep 30");
    let t = new(&m, vec![Some(r.id)]);
    m.maski.run_trial(&t.id).unwrap();
    assert_eq!(m.maski.run_trial(&t.id).unwrap_err().code, "trial.alreadyRunning");
    assert_eq!(m.maski.delete_trial(&t.id).unwrap_err().code, "trial.alreadyRunning");
    m.maski.cancel_trial(&t.id);
    assert_eq!(finished(&m, &t.id).arms[0].state, ArmState::Cancelled);
}
