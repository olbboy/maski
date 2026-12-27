//! Would this content load, and behave the same, in a given agent?
use crate::agents::{Agent, SHARED};
use crate::skillmd::SkillMd;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LintLevel {
    Note,
    Warning,
    /// The agent will not load the skill, or will load it without its trigger text.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Lint {
    pub code: String,
    pub level: LintLevel,
    /// What the message is about: a field name, a length, a limit.
    pub params: Vec<String>,
}

fn lint(code: &str, level: LintLevel, params: &[&str]) -> Lint {
    Lint { code: code.into(), level, params: params.iter().map(ToString::to_string).collect() }
}

pub fn is_portable_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn check(folder: &str, md: &SkillMd, agent: &Agent) -> Vec<Lint> {
    use LintLevel::{Error, Note, Warning};
    let mut out = Vec::new();
    match md.problem.as_deref() {
        Some("missingFrontmatter") => {
            out.push(lint("missingFrontmatter", Error, &[]));
            return out;
        }
        Some(p) => out.push(lint(p, Warning, &[])),
        None => {}
    }
    let declared = md.name.as_deref().unwrap_or(folder);
    if !is_portable_name(declared) {
        out.push(lint("nameNotPortable", if agent.strict_name { Error } else { Warning }, &[declared]));
    }
    if declared != folder {
        out.push(lint("nameDiffersFromFolder", if agent.strict_name { Error } else { Note }, &[declared, folder]));
    }
    let len = md.description.chars().count();
    if len == 0 {
        out.push(lint("descriptionMissing", Error, &[]));
    } else if let Some(max) = agent.max_description.filter(|m| len > *m) {
        out.push(lint("descriptionTooLong", Warning, &[&len.to_string(), &max.to_string()]));
    }
    if agent.id != SHARED {
        // Fields from the open format are accepted everywhere even when they do nothing.
        let inert = ["license", "compatibility", "metadata"];
        for f in &md.fields {
            if !agent.fields.contains(&f.as_str()) && !inert.contains(&f.as_str()) {
                out.push(lint("fieldIgnored", Note, &[f]));
            }
        }
    }
    if md.body_tokens > 6000 {
        out.push(lint("bodyLarge", Warning, &[&md.body_tokens.to_string()]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{agents::find, skillmd::parse};

    fn codes(folder: &str, text: &str, agent: &str) -> Vec<(String, LintLevel)> {
        check(folder, &parse(text), find(agent).unwrap()).into_iter().map(|l| (l.code, l.level)).collect()
    }

    #[test]
    fn same_text_is_judged_per_agent() {
        let text = "---\nname: My Skill\ndescription: x\nhooks: {}\n---\n";
        assert_eq!(
            codes("my-skill", text, "copilot"),
            [
                ("nameNotPortable".into(), LintLevel::Error),
                ("nameDiffersFromFolder".into(), LintLevel::Error),
                ("fieldIgnored".into(), LintLevel::Note),
            ]
        );
        assert_eq!(
            codes("my-skill", text, "claude"),
            [("nameNotPortable".into(), LintLevel::Warning), ("nameDiffersFromFolder".into(), LintLevel::Note)]
        );
    }

    #[test]
    fn description_limits_differ() {
        let text = format!("---\nname: a\ndescription: {}\n---\n", "x".repeat(1200));
        assert_eq!(codes("a", &text, "copilot"), [("descriptionTooLong".into(), LintLevel::Warning)]);
        assert!(codes("a", &text, "claude").is_empty());
    }
}
