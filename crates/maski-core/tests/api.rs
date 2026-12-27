//! The single entry point used by every interface.
mod common;
use common::Machine;
use maski_core::api::call;
use serde_json::{Value, json};

#[test]
fn a_whole_round_through_the_entry_point() {
    let m = Machine::new();
    let r = m.release("one");
    let c = |method: &str, p: Value| call(&m.maski, method, &p).unwrap_or_else(|e| panic!("{method}: {e:?}"));
    c("attest", json!({"release": r.id, "agent": "claude", "verdict": "pass", "note": ""}));
    let changes = json!([{"skill": "demo", "agent": "claude", "scope": "global", "release": r.id}]);
    let plan = c("plan", json!({"changes": changes}));
    let d = c("deploy", json!({"changes": changes, "token": plan["token"]}));
    c("rollback", json!({"id": d["id"]}));
    assert!(!m.home(".claude/skills/demo").exists());
    c("scan", json!({}));
    for method in [
        "overview",
        "skills",
        "agents",
        "audit",
        "history",
        "sources",
        "trials",
        "projects",
        "projects.suggest",
        "sets",
        "settings",
        "about",
    ] {
        c(method, json!({}));
    }
    assert_eq!(c("skill", json!({"name": "demo"}))["releases"][0]["id"], r.id);
    let settings = c("settings", json!({}));
    c("settings.save", settings);
}

#[test]
fn mistakes_come_back_as_codes() {
    let m = Machine::new();
    let code = |method: &str, p: Value| call(&m.maski, method, &p).unwrap_err().code;
    assert_eq!(code("nope", json!({})), "api.unknownMethod");
    assert_eq!(code("skill", json!({})), "api.badArgument");
    assert_eq!(code("skill", json!({"name": "x"})), "skill.notFound");
}
