//! SKILL.md frontmatter, plus the token estimate shown as context cost.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillMd {
    pub name: Option<String>,
    pub description: String,
    pub license: Option<String>,
    pub allowed_tools: Vec<String>,
    pub model: Option<String>,
    /// Every top-level frontmatter key, in file order, for per-agent compatibility checks.
    pub fields: Vec<String>,
    /// Set when the YAML block is missing or cannot be parsed.
    pub problem: Option<String>,
    pub body_tokens: u32,
    pub description_tokens: u32,
}

/// Rough count. English averages ~4 chars per token; scripts outside ASCII cost more, so each
/// non-ASCII char counts for about half a token. Always presented to the user as an estimate.
pub fn estimate_tokens(text: &str) -> u32 {
    let ascii = text.chars().filter(char::is_ascii).count() as f32;
    let other = text.chars().count() as f32 - ascii;
    (ascii / 4.0 + other / 2.0).ceil() as u32
}

/// Splits the leading `---` block from the body. Accepts BOM and CRLF.
pub fn split_frontmatter(text: &str) -> (Option<&str>, &str) {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = t.strip_prefix("---").and_then(|r| r.strip_prefix("\r\n").or(r.strip_prefix('\n'))) else {
        return (None, t);
    };
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return (Some(&rest[..at]), &rest[at + line.len()..]);
        }
        at += line.len();
    }
    (None, t)
}

pub fn parse(text: &str) -> SkillMd {
    let (front, body) = split_frontmatter(text);
    let mut out = SkillMd { body_tokens: estimate_tokens(body), ..Default::default() };
    let Some(front) = front else {
        out.problem = Some("missingFrontmatter".into());
        return out;
    };
    let map = match serde_yaml_ng::from_str::<serde_yaml_ng::Value>(front) {
        Ok(serde_yaml_ng::Value::Mapping(m)) => m,
        Ok(_) => {
            out.problem = Some("frontmatterNotMapping".into());
            return out;
        }
        Err(_) => {
            // Unquoted colons in descriptions are common, so recover what a line reader would see.
            out.problem = Some("invalidYaml".into());
            for line in front.lines().filter(|l| !l.starts_with([' ', '\t', '#'])) {
                let Some((k, v)) = line.split_once(':') else { continue };
                let v = v.trim().trim_matches(['"', '\'']).to_string();
                out.fields.push(k.trim().into());
                match k.trim() {
                    "name" => out.name = Some(v),
                    "description" => out.description = v,
                    _ => {}
                }
            }
            out.description_tokens = estimate_tokens(&out.description);
            return out;
        }
    };
    let text_of = |v: &serde_yaml_ng::Value| match v {
        serde_yaml_ng::Value::String(s) => Some(s.trim().to_string()),
        serde_yaml_ng::Value::Number(n) => Some(n.to_string()),
        serde_yaml_ng::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    for (k, v) in &map {
        let Some(key) = k.as_str() else { continue };
        out.fields.push(key.into());
        match key {
            "name" => out.name = text_of(v),
            "description" => out.description = text_of(v).unwrap_or_default(),
            "license" => out.license = text_of(v),
            "model" => out.model = text_of(v),
            "allowed-tools" => {
                out.allowed_tools = match v {
                    serde_yaml_ng::Value::Sequence(s) => s.iter().filter_map(text_of).collect(),
                    other => text_of(other).map(|s| split_tools(&s)).unwrap_or_default(),
                }
            }
            _ => {}
        }
    }
    out.description_tokens = estimate_tokens(&out.description);
    out
}

/// "Read, Bash(git status:*) Edit" is three entries; separators inside parentheses do not count.
fn split_tools(s: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && (c == ',' || c.is_whitespace()) {
            out.push(String::new());
        } else {
            out.last_mut().expect("never empty").push(c);
        }
    }
    out.retain(|t| !t.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_multiline_description_and_tools() {
        let md = parse(
            "---\nname: demo\ndescription: >\n  Use when\n  testing\nallowed-tools: Read, Bash(git add:*, git status) Edit\nhooks: {}\n---\nBody",
        );
        assert_eq!(md.name.as_deref(), Some("demo"));
        assert_eq!(md.description, "Use when testing");
        assert_eq!(md.allowed_tools, ["Read", "Bash(git add:*, git status)", "Edit"]);
        assert_eq!(md.fields, ["name", "description", "allowed-tools", "hooks"]);
        assert_eq!(md.problem, None);
    }

    #[test]
    fn unquoted_colon_is_reported_but_still_readable() {
        let md = parse("---\nname: demo\ndescription: Use when: something\n---\n");
        assert_eq!(md.problem.as_deref(), Some("invalidYaml"));
        assert_eq!(md.description, "Use when: something");
    }

    #[test]
    fn crlf_and_missing_frontmatter() {
        assert_eq!(parse("---\r\nname: a\r\n---\r\nx").name.as_deref(), Some("a"));
        assert_eq!(parse("# Title").problem.as_deref(), Some("missingFrontmatter"));
        assert_eq!(parse("---\nname: a\n").problem.as_deref(), Some("missingFrontmatter"));
    }
}
