//! One entry point for every interface: the desktop shell, the command line and the test server.
use crate::error::{Error, Result};
use crate::library::Maski;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::sync::Arc;

fn arg<T: DeserializeOwned>(p: &Value, key: &str) -> Result<T> {
    serde_json::from_value(p.get(key).cloned().unwrap_or(Value::Null))
        .map_err(|e| Error::new("api.badArgument", format!("{key}: {e}")))
}

fn all<T: DeserializeOwned>(p: &Value) -> Result<T> {
    serde_json::from_value(p.clone()).map_err(|e| Error::new("api.badArgument", e.to_string()))
}

fn out(v: impl Serialize) -> Result<Value> {
    Ok(serde_json::to_value(v)?)
}

/// Runs one method. Blocking: callers put it on a worker thread.
pub fn call(m: &Arc<Maski>, method: &str, p: &Value) -> Result<Value> {
    let text = |k: &str| arg::<String>(p, k);
    let maybe = |k: &str| arg::<Option<String>>(p, k);
    match method {
        // Reading
        "scan" => m.rescan().and_then(|i| out(i.placements.len())),
        "overview" => m.overview().and_then(out),
        "skills" => m.skills().and_then(out),
        "skill" => m.skill(&text("name")?).and_then(out),
        "board" => m.board(&text("scope")?).and_then(out),
        "agents" => m.agents().and_then(out),
        "audit" => m.audit().and_then(out),
        "content.files" => m.content(&arg(p, "of")?).and_then(|c| out(c.files)),
        "content.text" => m.file_text(&arg(p, "of")?, &text("path")?).and_then(out),
        "content.diff" => m.diff(&arg(p, "old")?, &arg(p, "new")?).and_then(out),
        // Library
        "adopt" => m.adopt(&arg::<Vec<String>>(p, "skills")?).and_then(out),
        "release.edit" => m.edit_release(&text("id")?, arg(p, "edit")?).and_then(out),
        "attest" => m.attest(all(p)?).and_then(out),
        "attest.delete" => m.db().delete_attestation(&text("id")?).and_then(out),
        "attest.version" => out(m.agent_version(&text("agent")?)),
        "evidence.read" => m.read_evidence(&text("fileName")?, &text("text")?).and_then(out),
        "drift.resolve" => {
            let note = maybe("note")?.unwrap_or_default();
            m.resolve_drift(&text("skill")?, &text("agent")?, &text("scope")?, arg(p, "action")?, &note).and_then(out)
        }
        "hold" => {
            let db = m.db();
            let b = db.binding(&text("skill")?, &text("agent")?, &text("scope")?)?;
            let mut b = b.ok_or_else(|| Error::new("drift.notManaged", ""))?;
            b.held = arg(p, "held")?;
            db.set_binding(&b).and_then(out)
        }
        // Deployment
        "plan" => m.plan(&arg::<Vec<_>>(p, "changes")?).and_then(out),
        "deploy" => m.deploy(&arg::<Vec<_>>(p, "changes")?, &text("token")?, maybe("reason")?.as_deref()).and_then(out),
        "deploy.retryRestore" => m.retry_restore(&text("id")?).and_then(out),
        "deploy.settle" => m.settle(&text("id")?).and_then(out),
        "history" => m.deployments().and_then(out),
        "rollback" => m.rollback(&text("id")?, maybe("reason")?.as_deref()).and_then(out),
        // Sources and merging
        "sources" => m.db().sources().and_then(out),
        "source.browse" => m.browse_source(&text("url")?, maybe("reference")?.as_deref()).and_then(out),
        "source.import" => m
            .import_source(&text("url")?, maybe("reference")?.as_deref(), &arg::<Vec<String>>(p, "subdirs")?)
            .and_then(out),
        "source.check" => m.check_sources(arg::<Option<Vec<String>>>(p, "skills")?.as_deref()).and_then(out),
        "source.delete" => m.db().delete_source(&text("skill")?).and_then(out),
        "merge.preview" => m.merge_preview(&text("mine")?, &text("theirs")?).and_then(out),
        "merge.save" => {
            let note = maybe("note")?.unwrap_or_default();
            m.merge_save(&text("mine")?, &text("theirs")?, &arg(p, "resolutions")?, &note).and_then(out)
        }
        // Trials
        "trials" => m.trials(maybe("skill")?.as_deref()).and_then(out),
        "trial" => m.trial(&text("id")?).and_then(out),
        "trial.create" => m.create_trial(all(p)?).and_then(out),
        "trial.run" => m.run_trial(&text("id")?).and_then(out),
        "trial.cancel" => {
            m.cancel_trial(&text("id")?);
            Ok(Value::Null)
        }
        "trial.delete" => m.delete_trial(&text("id")?).and_then(out),
        // Projects, sets, settings
        "projects" => m.db().projects().and_then(out),
        "projects.suggest" => m.suggest_projects().and_then(out),
        "project.add" => m.add_project(&text("path")?).and_then(out),
        "project.remove" => {
            m.db().delete_project(&text("id")?)?;
            m.forget_inventory();
            Ok(Value::Null)
        }
        "project.exportLock" => m.export_lock(&text("id")?).and_then(out),
        "project.importLock" => m.import_lock(&text("id")?).and_then(out),
        "sets" => m.db().sets().and_then(out),
        "set.save" => m.db().set_set(&all(p)?).and_then(out),
        "set.delete" => m.db().delete_set(&text("name")?).and_then(out),
        "settings" => m.settings().and_then(out),
        "settings.save" => m.save_settings(&all(p)?).and_then(out),
        "about" => out(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "data": m.data.to_string_lossy(),
            "home": m.env.home.to_string_lossy(),
            "platform": std::env::consts::OS,
        })),
        _ => Err(Error::new("api.unknownMethod", method)),
    }
}
