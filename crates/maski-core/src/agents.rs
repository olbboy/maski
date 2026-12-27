//! What each coding agent reads, in which order, and what it accepts.
//!
//! This is data, not behaviour: when an agent changes its folders, only this table changes.
//! Sources for every row: plans/261228-0212-maski-desktop/research_notes/…/02-hop-dong-ade.md
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// The folder most agents read in common. Deploying there reaches all of them at once.
pub const SHARED: &str = "shared";
pub const GLOBAL: &str = "global";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Collision {
    /// The first folder in reading order wins; the others are invisible.
    FirstWins,
    /// Every copy is listed, so the model sees the skill twice.
    KeepsAll,
    /// The vendor does not document it. Never guess.
    Undocumented,
}

pub struct Agent {
    pub id: &'static str,
    pub name: &'static str,
    /// Where Maski installs for this agent alone.
    pub global_dir: &'static str,
    /// `None` when the agent has no project folder of its own and uses the shared one.
    pub project_dir: Option<&'static str>,
    /// Folders read, highest priority first. Project folders are relative to the project root.
    pub reads_project: &'static [&'static str],
    pub reads_global: &'static [&'static str],
    pub project_first: bool,
    pub collision: Collision,
    /// True when the order between folders of the same scope is not documented.
    pub same_scope_unclear: bool,
    /// Frontmatter keys that have an effect. Empty for the shared folder.
    pub fields: &'static [&'static str],
    pub max_description: Option<usize>,
    /// A name mismatch or bad characters stop the skill from loading.
    pub strict_name: bool,
    /// Tokens reserved for the skill listing, when documented.
    pub listing_budget: Option<u32>,
    pub cli: Option<&'static str>,
    pub instructions_global: &'static [&'static str],
    pub instructions_project: &'static [&'static str],
}

const PORTABLE: &[&str] = &["name", "description", "license", "compatibility", "metadata"];

pub const AGENTS: &[Agent] = &[
    Agent {
        id: "claude",
        name: "Claude Code",
        global_dir: "~/.claude/skills",
        project_dir: Some(".claude/skills"),
        reads_project: &[".claude/skills"],
        reads_global: &["~/.claude/skills"],
        project_first: false,
        collision: Collision::FirstWins,
        same_scope_unclear: false,
        fields: &[
            "name",
            "description",
            "when_to_use",
            "argument-hint",
            "arguments",
            "disable-model-invocation",
            "user-invocable",
            "allowed-tools",
            "disallowed-tools",
            "model",
            "effort",
            "context",
            "agent",
            "background",
            "hooks",
            "paths",
            "shell",
        ],
        max_description: Some(1536),
        strict_name: false,
        // 1% of a 200k window.
        listing_budget: Some(2000),
        cli: Some("claude"),
        instructions_global: &["~/.claude/CLAUDE.md"],
        instructions_project: &["CLAUDE.md", ".claude/CLAUDE.md"],
    },
    Agent {
        id: "codex",
        name: "Codex",
        global_dir: "~/.codex/skills",
        project_dir: Some(".codex/skills"),
        reads_project: &[".agents/skills", ".codex/skills"],
        reads_global: &["~/.agents/skills", "~/.codex/skills"],
        project_first: true,
        collision: Collision::KeepsAll,
        same_scope_unclear: false,
        fields: &["name", "description", "metadata"],
        max_description: None,
        strict_name: false,
        // 8,000 characters when the context size is unknown.
        listing_budget: Some(2000),
        cli: Some("codex"),
        instructions_global: &["~/.codex/AGENTS.md"],
        instructions_project: &["AGENTS.md"],
    },
    Agent {
        id: "cursor",
        name: "Cursor",
        global_dir: "~/.cursor/skills",
        project_dir: Some(".cursor/skills"),
        reads_project: &[".cursor/skills", ".agents/skills", ".claude/skills", ".codex/skills"],
        reads_global: &["~/.cursor/skills", "~/.agents/skills", "~/.claude/skills", "~/.codex/skills"],
        project_first: true,
        collision: Collision::Undocumented,
        same_scope_unclear: true,
        fields: &["name", "description", "paths", "globs", "disable-model-invocation", "icon", "color", "metadata"],
        max_description: None,
        strict_name: true,
        listing_budget: None,
        cli: Some("cursor-agent"),
        instructions_global: &[],
        instructions_project: &["AGENTS.md"],
    },
    Agent {
        id: "grok",
        name: "Grok CLI",
        global_dir: "~/.grok/skills",
        project_dir: Some(".grok/skills"),
        reads_project: &[".grok/skills", ".agents/skills", ".claude/skills", ".cursor/skills"],
        reads_global: &["~/.grok/skills", "~/.agents/skills", "~/.claude/skills", "~/.cursor/skills"],
        project_first: true,
        collision: Collision::FirstWins,
        same_scope_unclear: true,
        fields: &[
            "name",
            "description",
            "when-to-use",
            "allowed-tools",
            "argument-hint",
            "user-invocable",
            "disable-model-invocation",
            "model",
            "effort",
        ],
        max_description: None,
        strict_name: false,
        listing_budget: None,
        cli: Some("grok"),
        instructions_global: &[],
        instructions_project: &["AGENTS.md", "CLAUDE.md"],
    },
    Agent {
        id: "gemini",
        name: "Gemini CLI",
        global_dir: "~/.gemini/skills",
        project_dir: Some(".gemini/skills"),
        reads_project: &[".agents/skills", ".gemini/skills"],
        reads_global: &["~/.agents/skills", "~/.gemini/skills"],
        project_first: true,
        collision: Collision::FirstWins,
        same_scope_unclear: false,
        fields: &["name", "description"],
        max_description: None,
        strict_name: false,
        listing_budget: None,
        cli: Some("gemini"),
        instructions_global: &["~/.gemini/GEMINI.md"],
        instructions_project: &["GEMINI.md"],
    },
    Agent {
        id: "antigravity",
        name: "Antigravity",
        global_dir: "~/.gemini/config/skills",
        project_dir: None,
        reads_project: &[".agents/skills", ".agent/skills"],
        reads_global: &[
            "~/.gemini/config/skills",
            "~/.agents/skills",
            "~/.gemini/antigravity-cli/skills",
            "~/.gemini/skills",
            "~/.gemini/antigravity/skills",
        ],
        project_first: true,
        collision: Collision::FirstWins,
        same_scope_unclear: false,
        fields: &["name", "description", "disable-slash-command"],
        max_description: None,
        strict_name: false,
        listing_budget: Some(20_000),
        cli: Some("agy"),
        instructions_global: &["~/.gemini/config/AGENTS.md"],
        instructions_project: &["AGENTS.md", "GEMINI.md"],
    },
    Agent {
        id: "opencode",
        name: "OpenCode",
        global_dir: "~/.config/opencode/skills",
        project_dir: Some(".opencode/skills"),
        reads_project: &[".opencode/skills", ".claude/skills", ".agents/skills"],
        reads_global: &["~/.config/opencode/skills", "~/.claude/skills", "~/.agents/skills"],
        project_first: true,
        collision: Collision::FirstWins,
        same_scope_unclear: true,
        fields: &["name", "description", "metadata", "disable-model-invocation"],
        max_description: None,
        strict_name: false,
        listing_budget: None,
        cli: Some("opencode"),
        instructions_global: &["~/.config/opencode/AGENTS.md"],
        instructions_project: &["AGENTS.md"],
    },
    Agent {
        id: "copilot",
        name: "GitHub Copilot",
        global_dir: "~/.copilot/skills",
        project_dir: Some(".github/skills"),
        reads_project: &[".github/skills", ".agents/skills", ".claude/skills"],
        reads_global: &["~/.copilot/skills", "~/.agents/skills"],
        project_first: true,
        collision: Collision::FirstWins,
        same_scope_unclear: false,
        fields: &[
            "name",
            "description",
            "argument-hint",
            "allowed-tools",
            "user-invocable",
            "disable-model-invocation",
            "license",
        ],
        max_description: Some(1024),
        strict_name: true,
        listing_budget: None,
        cli: Some("copilot"),
        instructions_global: &["~/.copilot/copilot-instructions.md"],
        instructions_project: &[".github/copilot-instructions.md", "AGENTS.md"],
    },
    Agent {
        id: "devin",
        name: "Devin (Windsurf)",
        global_dir: "~/.config/devin/skills",
        project_dir: Some(".devin/skills"),
        reads_project: &[".devin/skills", ".agents/skills", ".windsurf/skills"],
        reads_global: &["~/.config/devin/skills", "~/.agents/skills"],
        project_first: true,
        collision: Collision::Undocumented,
        same_scope_unclear: true,
        fields: &[
            "name",
            "description",
            "argument-hint",
            "model",
            "subagent",
            "agent",
            "allowed-tools",
            "permissions",
            "triggers",
        ],
        max_description: None,
        strict_name: false,
        listing_budget: None,
        cli: Some("devin"),
        instructions_global: &[],
        instructions_project: &["AGENTS.md"],
    },
    Agent {
        id: SHARED,
        name: "Dùng chung (.agents)",
        global_dir: "~/.agents/skills",
        project_dir: Some(".agents/skills"),
        reads_project: &[],
        reads_global: &[],
        project_first: true,
        collision: Collision::FirstWins,
        same_scope_unclear: false,
        fields: PORTABLE,
        max_description: Some(1024),
        strict_name: true,
        listing_budget: None,
        cli: None,
        instructions_global: &[],
        instructions_project: &[],
    },
];

pub fn find(id: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|a| a.id == id)
}

/// Agents that load skills from the shared folder.
pub fn shared_readers() -> impl Iterator<Item = &'static Agent> {
    AGENTS.iter().filter(|a| a.reads_global.contains(&"~/.agents/skills"))
}

/// Home folder and environment, injected so tests never touch the real machine.
#[derive(Debug, Clone)]
pub struct Env {
    pub home: PathBuf,
    pub vars: HashMap<String, String>,
}

/// Variables that move an agent's folder, by the folder they replace.
pub(crate) const MOVED: &[(&str, &str)] = &[
    ("~/.claude/", "CLAUDE_CONFIG_DIR"),
    ("~/.codex/", "CODEX_HOME"),
    ("~/.grok/", "GROK_HOME"),
    ("~/.config/opencode/", "OPENCODE_CONFIG_DIR"),
    ("~/.copilot/", "COPILOT_HOME"),
];

impl Env {
    pub fn from_system() -> Option<Self> {
        // `vars` would stop the app on a single value that is not proper text.
        let vars = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)));
        Some(Self { home: dirs::home_dir()?, vars: vars.collect() })
    }

    /// Resolves a `~/…` contract path, honouring the relocation variables agents support.
    pub fn resolve(&self, path: &str) -> PathBuf {
        for (prefix, var) in MOVED {
            if let Some(rest) = path.strip_prefix(prefix)
                && let Some(dir) = self.vars.get(*var).filter(|v| !v.is_empty())
            {
                return Path::new(dir).join(rest);
            }
        }
        if cfg!(windows)
            && let Some(rest) = path.strip_prefix("~/.config/devin/")
            && let Some(appdata) = self.vars.get("APPDATA")
        {
            return Path::new(appdata).join("devin").join(rest);
        }
        match path.strip_prefix("~/") {
            Some(rest) => rest.split('/').fold(self.home.clone(), |p, part| p.join(part)),
            None => PathBuf::from(path),
        }
    }

    /// An agent counts as present when its config folder exists.
    pub fn is_present(&self, agent: &Agent) -> bool {
        self.resolve(agent.global_dir).parent().is_some_and(Path::exists)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_claude_ignores_the_shared_folder() {
        let not_reading: Vec<_> =
            AGENTS.iter().filter(|a| a.id != SHARED && !shared_readers().any(|r| r.id == a.id)).map(|a| a.id).collect();
        assert_eq!(not_reading, ["claude"]);
    }

    #[test]
    fn every_install_folder_is_one_the_agent_reads() {
        for a in AGENTS.iter().filter(|a| a.id != SHARED) {
            assert!(a.reads_global.contains(&a.global_dir), "{}", a.id);
            assert!(a.project_dir.is_none_or(|d| a.reads_project.contains(&d)), "{}", a.id);
        }
    }

    #[test]
    fn relocation_variables_move_the_folder() {
        let env = Env { home: "/h".into(), vars: [("CODEX_HOME".into(), "/x/codex".into())].into() };
        assert_eq!(env.resolve("~/.codex/skills"), Path::new("/x/codex/skills"));
        assert_eq!(env.resolve("~/.claude/skills"), Path::new("/h/.claude/skills"));
    }
}
