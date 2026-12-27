//! Health of what is installed: context cost, format problems, overlapping triggers, abilities.
use crate::agents::{AGENTS, GLOBAL, SHARED};
use crate::bundle::{self, Limits};
use crate::error::Result;
use crate::library::Maski;
use crate::lint::{self, Lint, LintLevel};
use crate::risk::{self, RiskLevel, RiskReport};
use crate::scan::{self, LoadState, Placement};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Cost {
    pub skill: String,
    pub tokens: u32,
    /// Times Claude Code called it, when the user allowed reading transcripts.
    pub uses: Option<u32>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Budget {
    pub agent: String,
    pub skills: u32,
    /// Estimated tokens the skill list takes in every session.
    pub tokens: u32,
    /// Documented size of the list, if the vendor publishes one.
    pub limit: Option<u32>,
    pub heaviest: Vec<Cost>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Overlap {
    pub a: String,
    pub b: String,
    /// Share of meaningful words the two descriptions have in common, 0 to 1.
    pub score: f32,
    pub words: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillLint {
    pub skill: String,
    pub agents: Vec<String>,
    pub item: Lint,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillRisk {
    pub skill: String,
    pub path: String,
    pub digest: String,
    pub report: RiskReport,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Audit {
    pub budgets: Vec<Budget>,
    pub lints: Vec<SkillLint>,
    pub overlaps: Vec<Overlap>,
    /// Skills that can do more than give instructions, most capable first.
    pub risks: Vec<SkillRisk>,
    pub scanned: u32,
    /// Folders too large or unreadable, so nothing above covers them.
    pub not_read: Vec<String>,
    pub usage_read: bool,
}

/// Reading every file again for unchanged content would make the screen slow for no new answer.
static REPORTS: LazyLock<Mutex<HashMap<String, RiskReport>>> = LazyLock::new(Mutex::default);

impl Maski {
    pub fn audit(&self) -> Result<Audit> {
        let inventory = self.inventory()?;
        let usage_read = self.settings()?.read_usage;
        let uses = if usage_read { self.claude_usage() } else { HashMap::new() };
        let mut by_name: BTreeMap<&str, Vec<&Placement>> = BTreeMap::new();
        for p in inventory.placements.iter().filter(|p| p.scope == GLOBAL) {
            by_name.entry(&p.skill).or_default().push(p);
        }

        let mut budgets = Vec::new();
        let mut lints: BTreeMap<(String, String), SkillLint> = BTreeMap::new();
        for a in AGENTS.iter().filter(|a| a.id != SHARED && self.env.is_present(a)) {
            let plugin_folder = format!("~/.{}/plugins", a.id);
            let mut costs = Vec::new();
            for (name, places) in &by_name {
                let seen = scan::effective(a, GLOBAL, places);
                let loaded: Vec<&&Placement> = if seen.state == LoadState::Absent {
                    places.iter().filter(|p| p.plugin.is_some() && p.folder == plugin_folder).take(1).collect()
                } else {
                    // An agent that lists every copy pays for every copy.
                    let all = seen.state == LoadState::Several;
                    let shown =
                        |p: &&&Placement| Some(&p.path) == seen.path.as_ref() || (all && seen.hidden.contains(&p.path));
                    places.iter().filter(shown).collect()
                };
                let tokens: u32 = loaded.iter().filter_map(|p| p.md.as_ref()).map(|m| m.description_tokens + 8).sum();
                if tokens == 0 {
                    continue;
                }
                let called = (usage_read && a.id == "claude").then(|| uses.get(*name).copied().unwrap_or(0));
                costs.push(Cost { skill: (*name).into(), tokens, uses: called });
                let own = loaded.iter().filter(|p| p.plugin.is_none()).filter_map(|p| p.md.as_ref());
                for l in own.flat_map(|m| lint::check(name, m, a)).filter(|l| l.level != LintLevel::Note) {
                    let key = ((*name).to_string(), format!("{}{:?}", l.code, l.level));
                    let entry = lints.entry(key).or_insert_with(|| SkillLint {
                        skill: (*name).into(),
                        agents: Vec::new(),
                        item: l,
                    });
                    if !entry.agents.contains(&a.id.to_string()) {
                        entry.agents.push(a.id.into());
                    }
                }
            }
            costs.sort_by_key(|c| std::cmp::Reverse(c.tokens));
            budgets.push(Budget {
                agent: a.id.into(),
                skills: costs.len() as u32,
                tokens: costs.iter().map(|c| c.tokens).sum(),
                limit: a.listing_budget,
                heaviest: costs.into_iter().take(12).collect(),
            });
        }
        budgets.sort_by_key(|b| std::cmp::Reverse(b.tokens));

        let own: Vec<&Placement> = by_name.values().flatten().filter(|p| p.plugin.is_none()).copied().collect();
        let mut distinct: HashMap<&str, &Placement> = HashMap::new();
        for p in &own {
            if let Some(d) = &p.digest {
                distinct.entry(d).or_insert(p);
            }
        }
        let mut risks: Vec<SkillRisk> = distinct
            .par_iter()
            .filter_map(|(d, p)| self.live_risk(d, p))
            .filter(|r| r.report.level > RiskLevel::Low)
            .collect();
        risks.sort_by(|a, b| {
            let weight = |r: &SkillRisk| (r.report.level, r.report.findings.iter().filter(|f| !f.example).count());
            weight(b).cmp(&weight(a)).then_with(|| a.skill.cmp(&b.skill))
        });
        // The list shows why a skill is on it; the full report stays with the release.
        for r in &mut risks {
            let mut seen: HashMap<String, u8> = HashMap::new();
            r.report.findings.retain(|f| {
                let n = seen.entry(f.rule.to_string()).or_default();
                *n = n.saturating_add(1);
                !f.example && *n <= 2
            });
        }
        let mut lints: Vec<SkillLint> = lints.into_values().collect();
        lints.sort_by_key(|l| (std::cmp::Reverse(l.item.level), l.skill.clone()));
        let mut not_read: Vec<String> = own.iter().filter(|p| p.digest.is_none()).map(|p| p.path.clone()).collect();
        not_read.sort();
        Ok(Audit {
            budgets,
            lints,
            overlaps: overlaps(&own),
            risks,
            scanned: distinct.len() as u32,
            not_read,
            usage_read,
        })
    }

    fn live_risk(&self, digest: &str, p: &Placement) -> Option<SkillRisk> {
        let wrap = |report| SkillRisk { skill: p.skill.clone(), path: p.path.clone(), digest: digest.into(), report };
        if let Some(r) = REPORTS.lock().unwrap_or_else(|e| e.into_inner()).get(digest) {
            return Some(wrap(r.clone()));
        }
        // Hashes are not needed again, only the list of files and their bytes.
        let b = bundle::read(Path::new(&p.path), Limits::default(), None).ok()?;
        let md = p.md.clone().unwrap_or_default();
        let report = risk::assess(&b.files, &b.issues, &md, |f| std::fs::read(b.root.join(&f.path)).ok());
        REPORTS.lock().unwrap_or_else(|e| e.into_inner()).insert(digest.into(), report.clone());
        Some(wrap(report))
    }

    /// Counts skill calls in Claude Code transcripts. Only names and totals leave this function.
    fn claude_usage(&self) -> HashMap<String, u32> {
        static CALL: LazyLock<regex::bytes::Regex> = LazyLock::new(|| {
            regex::bytes::Regex::new(r#""name":"Skill","input":\{"skill":"([A-Za-z0-9_.:\-]{1,120})""#).expect("static")
        });
        /// Size of a log when it was last read, and what was counted in it.
        type Counted = HashMap<PathBuf, (u64, HashMap<String, u32>)>;
        static SEEN: LazyLock<Mutex<Counted>> = LazyLock::new(Mutex::default);
        let files: Vec<(PathBuf, u64)> = walkdir::WalkDir::new(self.env.resolve("~/.claude/projects"))
            .max_depth(4)
            .into_iter()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
            .filter_map(|e| Some((e.path().to_path_buf(), std::fs::metadata(e.path()).ok()?.len())))
            .collect();
        files
            .into_par_iter()
            .map(|(path, len)| {
                if let Some((l, c)) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).get(&path)
                    && *l == len
                {
                    return c.clone();
                }
                let mut counts = HashMap::new();
                if let Ok(f) = std::fs::File::open(&path) {
                    use std::io::BufRead;
                    let mut r = std::io::BufReader::with_capacity(1 << 20, f);
                    let mut line = Vec::new();
                    while matches!(r.read_until(b'\n', &mut line), Ok(n) if n > 0) {
                        for c in CALL.captures_iter(&line) {
                            *counts.entry(String::from_utf8_lossy(&c[1]).into_owned()).or_insert(0) += 1;
                        }
                        line.clear();
                    }
                }
                SEEN.lock().unwrap_or_else(|e| e.into_inner()).insert(path, (len, counts.clone()));
                counts
            })
            .reduce(HashMap::new, |mut a, b| {
                for (k, v) in b {
                    *a.entry(k).or_insert(0) += v;
                }
                a
            })
    }
}

const COMMON: &[&str] = &[
    "about", "after", "agent", "agents", "also", "asks", "based", "before", "both", "build", "claude", "code",
    "create", "each", "file", "files", "from", "have", "into", "like", "make", "more", "need", "needs", "only",
    "other", "over", "project", "real", "skill", "such", "that", "their", "them", "then", "this", "tool", "trigger",
    "triggers", "used", "user", "users", "uses", "using", "wants", "when", "where", "which", "while", "with",
    "without", "work", "your",
];

fn words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 3 && !COMMON.contains(w))
        .map(Into::into)
        .collect()
}

/// Pairs of different skills whose descriptions would compete for the same request.
fn overlaps(placements: &[&Placement]) -> Vec<Overlap> {
    let mut texts: BTreeMap<&str, HashSet<String>> = BTreeMap::new();
    for p in placements {
        if let Some(m) = &p.md {
            texts.entry(&p.skill).or_insert_with(|| words(&m.description));
        }
    }
    let list: Vec<(&str, HashSet<String>)> = texts.into_iter().filter(|(_, w)| w.len() >= 6).collect();
    let mut out: Vec<Overlap> = (0..list.len())
        .into_par_iter()
        .flat_map_iter(|i| {
            let list = &list;
            (i + 1..list.len()).filter_map(move |j| {
                let (a, b) = (&list[i], &list[j]);
                let shared = a.1.intersection(&b.1).count();
                let score = shared as f32 / (a.1.len() + b.1.len() - shared) as f32;
                (score >= 0.34).then(|| {
                    let mut words: Vec<String> = a.1.intersection(&b.1).cloned().collect();
                    words.sort();
                    words.truncate(8);
                    Overlap { a: a.0.into(), b: b.0.into(), score, words }
                })
            })
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.a.cmp(&b.a)));
    out.truncate(60);
    out
}
