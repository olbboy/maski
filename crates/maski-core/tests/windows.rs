//! What only a real Windows machine can answer.
#![cfg(windows)]
mod common;
use common::Machine;
use maski_core::trial::{ArmState, NewTrial};
use std::time::{Duration, Instant};

/// Agents installed with npm are `.cmd` files that hand everything on to Node.
#[test]
fn an_agent_installed_as_a_cmd_file_gets_the_whole_prompt() {
    let m = Machine::new();
    m.write(&m.dir.path().join("bin/claude.cmd"), "@ECHO off\r\nnode \"%~dp0\\claude.js\" %*\r\n");
    let js = r#"const fs = require("fs");
if (process.argv[2] === "--version") console.log("9.9.9");
else {
  const last = process.argv.at(-1);
  console.log(JSON.stringify(last === "--" || last === "--no-session-persistence" ? fs.readFileSync(0, "utf8") : last));
}"#;
    m.write(&m.dir.path().join("bin/claude.js"), js);
    let r = m.release("one");
    m.maski.rescan().unwrap();
    for prompt in ["one line \"quoted\" 100% & more ^ %PATH%", "dòng một\nline two & \"three\""] {
        let new = NewTrial {
            skill: "demo".into(),
            agent: "claude".into(),
            arms: vec![Some(r.id.clone())],
            prompt: prompt.into(),
            model: None,
        };
        let t = m.maski.create_trial(new).unwrap();
        m.maski.run_trial(&t.id).unwrap();
        let start = Instant::now();
        let arm = loop {
            let arm = m.maski.trial(&t.id).unwrap().arms.remove(0);
            if arm.state != ArmState::Running {
                break arm;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "still running");
            std::thread::sleep(Duration::from_millis(30));
        };
        assert_eq!(arm.state, ArmState::Done, "{:?}", arm.error);
        assert_eq!(serde_json::from_str::<String>(&arm.output).unwrap(), prompt);
    }
}
