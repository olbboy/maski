//! Trying versions side by side before deploying them.
//!
//! Each arm gets its own temporary folder holding one version of the skill. The agent runs with its
//! own permissions; Maski adds no flag that widens them and does not judge the output.
use crate::error::{At, Error, Result};
use crate::library::Maski;
use crate::model::{ReleaseStatus, new_id, now};
use crate::process;
use crate::scan;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use ts_rs::TS;

const LIMIT: Duration = Duration::from_secs(600);
const MAX_OUTPUT: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ArmState {
    Ready,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Arm {
    /// `None` is the comparison without the skill.
    pub release: Option<String>,
    pub name: String,
    pub digest: Option<String>,
    pub folder: String,
    pub state: ArmState,
    pub output: String,
    pub error: Option<String>,
    pub seconds: Option<f64>,
    /// Files the agent created in the workspace.
    pub created: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Trial {
    pub id: String,
    pub skill: String,
    pub agent: String,
    pub agent_version: Option<String>,
    pub model: Option<String>,
    pub prompt: String,
    /// Name the skill has inside the trial. Differs from the real one when a global copy would win.
    pub alias: String,
    /// To continue by hand in a terminal.
    pub command: String,
    pub arms: Vec<Arm>,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewTrial {
    pub skill: String,
    pub agent: String,
    /// Release ids; `null` runs without the skill.
    #[ts(type = "Array<string | null>")]
    pub arms: Vec<Option<String>>,
    #[serde(default)]
    pub prompt: String,
    pub model: Option<String>,
}

static RUNNING: LazyLock<Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>> = LazyLock::new(Mutex::default);

/// Non-interactive form of each agent's command, and the text to send on its standard input.
/// None of these skips a permission check.
fn command(agent: &str, program: &Path, prompt: &str, model: Option<&str>) -> Result<(Command, Option<String>)> {
    let batch = process::is_batch(program);
    let by_input = batch && matches!(agent, "claude" | "codex");
    if batch && !by_input && prompt.contains(['\n', '\r']) {
        return Err(Error::new("trial.oneLineOnly", agent));
    }
    let mut c = Command::new(program);
    let before: &[&str] = match agent {
        "claude" => &["-p", "--no-session-persistence"],
        "codex" => &["exec", "--skip-git-repo-check", "--ephemeral", "--color", "never"],
        // Trusts only the temporary folder created for this trial.
        "cursor" => &["-p", "--trust", "--output-format", "text"],
        "opencode" => &["run"],
        "grok" | "antigravity" | "gemini" | "copilot" => &[],
        _ => return Err(Error::new("trial.agentNotSupported", agent)),
    };
    c.args(before);
    if let Some(m) = model {
        c.args(["--model", m]);
    }
    match agent {
        "claude" if by_input => {}
        "codex" if by_input => {
            c.arg("-");
        }
        "grok" | "antigravity" | "gemini" | "copilot" => {
            c.args(["-p", prompt]);
        }
        _ => {
            c.args(["--", prompt]);
        }
    }
    Ok((c, by_input.then(|| prompt.to_string())))
}

impl Maski {
    /// Prepares one folder per version. Nothing runs yet and no agent is called.
    pub fn create_trial(&self, new: NewTrial) -> Result<Trial> {
        let agent = scan::agent(&new.agent)?;
        let cli = agent.cli.ok_or_else(|| Error::new("trial.agentNotSupported", agent.id))?;
        if new.arms.is_empty() || new.arms.len() > 4 {
            return Err(Error::new("trial.badArms", new.arms.len().to_string()));
        }
        for id in new.arms.iter().flatten() {
            // The agent runs with the user's own permissions, so unread content never gets that far.
            if matches!(self.db().release(id)?.status, ReleaseStatus::Candidate | ReleaseStatus::Rejected) {
                return Err(Error::new("trial.notReviewed", id));
            }
        }
        // An installed copy can win over the one under test, or be listed next to it.
        let installed = self.inventory()?.placements.iter().any(|p| p.scope == "global" && p.skill == new.skill);
        let alias = if installed { format!("{}-trial", new.skill) } else { new.skill.clone() };
        let id = new_id();
        let root = self.data.join("trials").join(&id);
        let mut arms = Vec::new();
        for (n, release) in new.arms.iter().enumerate() {
            let folder = root.join(["a", "b", "c", "d"][n]);
            std::fs::create_dir_all(&folder).at(&folder)?;
            let release = release.as_deref().map(|r| self.db().release(r)).transpose()?;
            if let Some(r) = &release {
                if r.skill != new.skill {
                    return Err(Error::new("plan.wrongSkill", &r.id));
                }
                let dir = scan::install_folder(agent, "trial");
                let dest = folder.join(dir).join(&alias);
                self.objects.materialize(&r.files, &dest)?;
                if alias != new.skill {
                    rename_skill(&dest.join("SKILL.md"), &alias)?;
                }
            }
            arms.push(Arm {
                name: release.as_ref().map(crate::deploy::name_of).unwrap_or_default(),
                digest: release.as_ref().map(|r| r.digest.clone()),
                release: release.map(|r| r.id),
                folder: folder.to_string_lossy().into(),
                state: ArmState::Ready,
                output: String::new(),
                error: None,
                seconds: None,
                created: Vec::new(),
            });
        }
        let trial = Trial {
            id,
            skill: new.skill,
            agent_version: self.agent_version(agent.id),
            agent: new.agent,
            model: new.model.filter(|m| !m.trim().is_empty()),
            prompt: new.prompt.trim().into(),
            alias,
            command: cli.into(),
            arms,
            created_at: now(),
        };
        self.save_trial(&trial)?;
        Ok(trial)
    }

    /// Runs every arm at once and returns immediately. Progress is read back with `trial`.
    pub fn run_trial(self: &Arc<Self>, id: &str) -> Result<Trial> {
        let mut trial = self.trial(id)?;
        if trial.prompt.is_empty() {
            return Err(Error::new("trial.noPrompt", id));
        }
        let agent = scan::agent(&trial.agent)?;
        let cli = agent.cli.unwrap_or_default();
        let program = process::which(&self.env, cli).ok_or_else(|| Error::new("trial.noProgram", cli))?;
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
            if running.contains_key(id) {
                return Err(Error::new("trial.alreadyRunning", id));
            }
            running.insert(id.into(), cancel.clone());
        }
        for a in &mut trial.arms {
            (a.state, a.output, a.error, a.seconds) = (ArmState::Running, String::new(), None, None);
        }
        self.save_trial(&trial)?;
        let (me, started) = (self.clone(), trial.clone());
        std::thread::spawn(move || {
            let shared = Mutex::new(started.clone());
            std::thread::scope(|s| {
                for n in 0..started.arms.len() {
                    let (me, shared, program, cancel, started) = (&me, &shared, &program, &cancel, &started);
                    s.spawn(move || {
                        let done = me.run_arm(started, n, program, cancel);
                        let mut t = shared.lock().unwrap_or_else(|e| e.into_inner());
                        t.arms[n] = done;
                        let _ = me.save_trial(&t);
                    });
                }
            });
            RUNNING.lock().unwrap_or_else(|e| e.into_inner()).remove(&started.id);
        });
        Ok(trial)
    }

    fn run_arm(&self, trial: &Trial, n: usize, program: &Path, cancel: &AtomicBool) -> Arm {
        let mut arm = trial.arms[n].clone();
        let folder = PathBuf::from(&arm.folder);
        let start = Instant::now();
        let result =
            command(&trial.agent, program, &trial.prompt, trial.model.as_deref()).and_then(|(mut c, input)| {
                c.current_dir(&folder)
                    .env_clear()
                    .envs(&self.env.vars)
                    .env("HOME", &self.env.home)
                    .env("NO_COLOR", "1");
                process::run_with(&mut c, input, LIMIT, Some(cancel))
            });
        arm.seconds = Some((start.elapsed().as_secs_f64() * 10.0).round() / 10.0);
        match result {
            Ok(o) => {
                arm.output = clip(&String::from_utf8_lossy(&o.stdout));
                arm.state = if o.ok { ArmState::Done } else { ArmState::Failed };
                arm.error = (!o.ok).then(|| clip(&o.stderr));
            }
            Err(e) => {
                arm.state = if e.code == "process.cancelled" { ArmState::Cancelled } else { ArmState::Failed };
                arm.error = Some(e.code.into());
            }
        }
        arm.created = walkdir::WalkDir::new(&folder)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
            .flatten()
            .filter(|e| e.file_type().is_file())
            .filter_map(|e| Some(e.path().strip_prefix(&folder).ok()?.to_string_lossy().into_owned()))
            .take(100)
            .collect();
        arm
    }

    pub fn cancel_trial(&self, id: &str) {
        if let Some(c) = RUNNING.lock().unwrap_or_else(|e| e.into_inner()).get(id) {
            c.store(true, Ordering::Relaxed);
        }
    }

    /// Stops every run and waits for the agents to end. Called when the app closes, so none keeps working unseen.
    pub fn stop_trials(&self) {
        let running = || RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        running().values().for_each(|c| c.store(true, Ordering::Relaxed));
        let start = Instant::now();
        while !running().is_empty() && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn trials(&self, skill: Option<&str>) -> Result<Vec<Trial>> {
        let db = self.db();
        let mut q = db.db.prepare_cached("SELECT body FROM trials ORDER BY id DESC")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            let t: Trial = serde_json::from_str(&r?)?;
            if skill.is_none_or(|s| s == t.skill) {
                out.push(settle(t));
            }
        }
        Ok(out)
    }

    pub fn trial(&self, id: &str) -> Result<Trial> {
        self.trials(None)?.into_iter().find(|t| t.id == id).ok_or_else(|| Error::new("trial.notFound", id))
    }

    pub fn delete_trial(&self, id: &str) -> Result<()> {
        // Looked up first: the id becomes part of a path that is deleted.
        let trial = self.trial(id)?;
        if trial.arms.iter().any(|a| a.state == ArmState::Running) {
            return Err(Error::new("trial.alreadyRunning", id));
        }
        let dir = self.data.join("trials").join(&trial.id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).at(&dir)?;
        }
        self.db().db.execute("DELETE FROM trials WHERE id = ?", [id])?;
        Ok(())
    }

    fn save_trial(&self, t: &Trial) -> Result<()> {
        self.db().db.execute(
            "INSERT OR REPLACE INTO trials VALUES (?,?,?)",
            params![t.id, serde_json::to_string(t)?, t.created_at],
        )?;
        Ok(())
    }

    /// Version reported by the agent's own command, remembered for this session.
    pub fn agent_version(&self, id: &str) -> Option<String> {
        static SEEN: LazyLock<Mutex<std::collections::HashMap<PathBuf, Option<String>>>> =
            LazyLock::new(Mutex::default);
        static NUMBER: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"\d+\.\d+[0-9A-Za-z.\-]*").expect("static"));
        let program = process::which(&self.env, crate::agents::find(id)?.cli?)?;
        if let Some(v) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).get(&program) {
            return v.clone();
        }
        let mut c = Command::new(&program);
        c.arg("--version").env_clear().envs(&self.env.vars).env("HOME", &self.env.home);
        let version = process::run(&mut c, Duration::from_secs(8), None)
            .ok()
            .and_then(|o| NUMBER.find(&String::from_utf8_lossy(&o.stdout)).map(|m| m.as_str().to_string()));
        SEEN.lock().unwrap_or_else(|e| e.into_inner()).insert(program, version.clone());
        version
    }
}

/// A trial marked as running that no thread owns was cut short by the app closing.
fn settle(mut t: Trial) -> Trial {
    if !RUNNING.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&t.id) {
        for a in t.arms.iter_mut().filter(|a| a.state == ArmState::Running) {
            a.state = ArmState::Cancelled;
        }
    }
    t
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(MAX_OUTPUT) {
        Some((at, _)) => format!("{}\n…", &text[..at]),
        None => text.trim_end().into(),
    }
}

fn rename_skill(file: &Path, alias: &str) -> Result<()> {
    let text = std::fs::read_to_string(file).at(file)?;
    static NAME: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?m)^name:.*$").expect("static"));
    let new = NAME.replacen(&text, 1, format!("name: {alias}").as_str());
    std::fs::write(file, new.as_bytes()).at(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(agent: &str, program: &str) -> Result<(Vec<String>, Option<String>)> {
        let (c, input) = command(agent, Path::new(program), "one\ntwo", Some("m"))?;
        Ok((c.get_args().map(|a| a.to_string_lossy().into()).collect(), input))
    }

    #[test]
    fn a_batch_file_never_gets_a_line_break_as_an_argument() {
        let (args, input) = sent("claude", "claude.cmd").unwrap();
        assert_eq!(
            (args.join(" "), input.as_deref()),
            ("-p --no-session-persistence --model m".into(), Some("one\ntwo"))
        );
        let (args, input) = sent("codex", "codex.CMD").unwrap();
        assert_eq!((args.last().unwrap().as_str(), input.as_deref()), ("-", Some("one\ntwo")));
        assert_eq!(sent("gemini", "gemini.cmd").unwrap_err().code, "trial.oneLineOnly");
        let (args, input) = sent("claude", "claude").unwrap();
        assert_eq!((args[args.len() - 2..].join(" "), input), ("-- one\ntwo".into(), None));
    }
}
