//! Reads result files from eval tools. Maski never scores anything itself.
//!
//! Totals are recomputed from individual runs where the file has them, because some tools write
//! placeholder or mislabelled summaries.
use crate::error::{Error, Result};
use crate::library::Maski;
use crate::model::{Evidence, Verdict};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ParsedEvidence {
    pub evidence: Evidence,
    /// What the numbers suggest. The user decides.
    pub suggested: Verdict,
}

impl Maski {
    /// Keeps the raw file and returns the numbers for the user to attach to a release.
    pub fn read_evidence(&self, file_name: &str, text: &str) -> Result<ParsedEvidence> {
        let mut evidence = parse(text)?;
        evidence.file_name = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name).into();
        evidence.sha256 = self.objects.put(text.as_bytes())?;
        let all_passed = evidence.failed.is_empty() && evidence.pass_rate.is_none_or(|r| r >= 1.0);
        Ok(ParsedEvidence { suggested: if all_passed { Verdict::Pass } else { Verdict::Fail }, evidence })
    }
}

pub fn parse(text: &str) -> Result<Evidence> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    if text.starts_with('<') {
        return junit(text);
    }
    let v: Value = serde_json::from_str(text).map_err(|e| Error::new("evidence.notReadable", e.to_string()))?;
    let found = if v["schemaVersion"].is_number() && v["cases"].is_array() {
        claude_plugin_eval(&v)
    } else if v["runs"].is_array() && v["run_summary"].is_object() {
        benchmark(&v)
    } else if v["expectations"].is_array() || v["assertion_results"].is_array() {
        grading(&v)
    } else if v["results"]["results"].is_array() {
        promptfoo(&v)
    } else {
        return Err(Error::new("evidence.unknownFormat", ""));
    };
    if found.runs == 0 {
        return Err(Error::new("evidence.noRuns", &found.format));
    }
    Ok(found)
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (mut n, mut sum) = (0u32, 0.0);
    for v in values {
        n += 1;
        sum += v;
    }
    (n > 0).then(|| sum / f64::from(n))
}

fn flag(b: bool) -> f64 {
    f64::from(u8::from(b))
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// Skips template placeholders such as `<model-name>`.
fn real_text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty() && !s.starts_with('<')).map(Into::into)
}

/// `claude plugin eval` → `aggregate-result.json`.
fn claude_plugin_eval(v: &Value) -> Evidence {
    let mut e = Evidence { format: "claudePluginEval".into(), ..Default::default() };
    if v["schemaVersion"] != 1 {
        e.caveats.push("newerSchema".into());
    }
    if v["partial"] == true {
        e.caveats.push("partialRun".into());
    }
    let arm = |name: &str| -> Vec<&Value> { list(&v["cases"]).flat_map(|c| list(&c["arms"][name])).collect() };
    let (with, without) = (arm("with"), arm("without"));
    let passed = |a: &[&Value]| mean(a.iter().map(|r| flag(r["passed"] == true)));
    let score = |a: &[&Value]| mean(a.iter().filter_map(|r| r["score"].as_f64()));
    e.cases = list(&v["cases"]).count() as u32;
    e.runs = with.len() as u32;
    (e.pass_rate, e.pass_rate_without) = (passed(&with), passed(&without));
    (e.score, e.score_without) = (score(&with), score(&without));
    e.cost_usd = v["costUsd"].as_f64();
    e.seconds = v["durationSeconds"].as_f64();
    e.model = real_text(&v["suite"]["modelOverride"]);
    e.started_at = real_text(&v["startedAt"]);
    e.failed = list(&v["cases"])
        .filter(|c| list(&c["arms"]["with"]).any(|r| r["passed"] != true))
        .filter_map(|c| real_text(&c["name"]))
        .collect();
    e
}

/// skill-creator → `benchmark.json`.
fn benchmark(v: &Value) -> Evidence {
    let mut e = Evidence { format: "skillCreatorBenchmark".into(), ..Default::default() };
    let of = |with: bool| -> Vec<&Value> {
        list(&v["runs"])
            .filter(|r| matches!(r["configuration"].as_str(), Some("with_skill" | "new_skill")) == with)
            .map(|r| &r["result"])
            .collect()
    };
    let (with, without) = (of(true), of(false));
    let rate = |a: &[&Value]| mean(a.iter().filter_map(|r| r["pass_rate"].as_f64()));
    let mut ids: Vec<String> = list(&v["runs"]).map(|r| r["eval_id"].to_string()).collect();
    ids.sort();
    ids.dedup();
    e.cases = ids.len() as u32;
    e.runs = with.len() as u32;
    (e.pass_rate, e.pass_rate_without) = (rate(&with), rate(&without));
    e.tokens = mean(with.iter().filter_map(|r| r["tokens"].as_f64()));
    e.seconds = mean(with.iter().filter_map(|r| r["time_seconds"].as_f64()));
    e.model = real_text(&v["metadata"]["executor_model"]);
    if e.model.is_none() {
        e.caveats.push("modelUnknown".into());
    }
    if e.tokens.is_some() {
        // The aggregation script substitutes output characters when token counts are missing.
        e.caveats.push("tokensMayBeCharacters".into());
    }
    if list(&v["runs"]).any(|r| r["configuration"] == "old_skill") {
        e.caveats.push("baselineIsOldVersion".into());
    }
    e.started_at = real_text(&v["metadata"]["timestamp"]);
    let mut failed: Vec<String> = list(&v["runs"])
        .filter(|r| matches!(r["configuration"].as_str(), Some("with_skill" | "new_skill")))
        .filter(|r| r["result"]["pass_rate"].as_f64().is_some_and(|p| p < 1.0))
        .map(|r| real_text(&r["eval_name"]).unwrap_or_else(|| r["eval_id"].to_string()))
        .collect();
    failed.sort();
    failed.dedup();
    e.failed = failed;
    e
}

/// skill-creator or agentskills.io → `grading.json`, one graded run.
fn grading(v: &Value) -> Evidence {
    let checks: Vec<&Value> = list(&v["expectations"]).chain(list(&v["assertion_results"])).collect();
    Evidence {
        format: "grading".into(),
        cases: 1,
        runs: u32::from(!checks.is_empty()),
        pass_rate: mean(checks.iter().map(|c| flag(c["passed"] == true))),
        seconds: v["timing"]["total_duration_seconds"].as_f64(),
        failed: checks.iter().filter(|c| c["passed"] != true).filter_map(|c| real_text(&c["text"])).collect(),
        caveats: vec!["singleRun".into(), "modelUnknown".into()],
        ..Default::default()
    }
}

fn promptfoo(v: &Value) -> Evidence {
    let rows: Vec<&Value> = list(&v["results"]["results"]).collect();
    let mut models: Vec<String> = rows.iter().filter_map(|r| real_text(&r["provider"]["id"])).collect();
    models.sort();
    models.dedup();
    let mut cases: Vec<i64> = rows.iter().filter_map(|r| r["testIdx"].as_i64()).collect();
    cases.sort_unstable();
    cases.dedup();
    let mut failed: Vec<String> = rows
        .iter()
        .filter(|r| r["success"] != true)
        .map(|r| real_text(&r["testCase"]["description"]).unwrap_or_else(|| format!("#{}", r["testIdx"])))
        .collect();
    failed.sort();
    failed.dedup();
    let costs: Vec<f64> = rows.iter().filter_map(|r| r["cost"].as_f64()).collect();
    Evidence {
        format: "promptfoo".into(),
        cases: cases.len() as u32,
        runs: rows.len() as u32,
        pass_rate: mean(rows.iter().map(|r| flag(r["success"] == true))),
        score: mean(rows.iter().filter_map(|r| r["score"].as_f64())),
        cost_usd: (!costs.is_empty()).then(|| costs.iter().sum()),
        tokens: v["results"]["stats"]["tokenUsage"]["total"].as_f64(),
        // Several providers in one file means the pass rate mixes them.
        caveats: if models.len() > 1 { vec!["severalProviders".into()] } else { vec![] },
        model: (models.len() == 1).then(|| models.remove(0)),
        started_at: real_text(&v["results"]["timestamp"]),
        failed,
        ..Default::default()
    }
}

fn junit(text: &str) -> Result<Evidence> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(text);
    let mut e = Evidence { format: "junit".into(), caveats: vec!["modelUnknown".into()], ..Default::default() };
    let (mut name, mut failed, mut inside) = (String::new(), false, false);
    let mut seconds = 0.0;
    loop {
        let event = reader.read_event().map_err(|x| Error::new("evidence.notReadable", x.to_string()))?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(t) | Event::Empty(t) => match t.name().as_ref() {
                "testcase" => {
                    let attr = |k: &str| t.try_get_attribute(k).ok().flatten().map(|a| a.value.into_owned());
                    e.runs += 1;
                    name = attr("name").unwrap_or_default();
                    seconds += attr("time").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                    (failed, inside) = (false, !empty);
                }
                "failure" | "error" if inside => failed = true,
                "skipped" if inside => {
                    e.runs -= 1;
                    inside = false;
                }
                _ => {}
            },
            Event::End(t) if t.name().as_ref() == "testcase" => {
                if failed {
                    e.failed.push(name.clone());
                }
                inside = false;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if e.runs == 0 {
        return Err(Error::new("evidence.noRuns", "junit"));
    }
    e.cases = e.runs;
    e.pass_rate = Some(1.0 - e.failed.len() as f64 / f64::from(e.runs));
    e.seconds = Some(seconds);
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_eval_is_recomputed_from_runs() {
        let v = json!({"schemaVersion": 1, "costUsd": 0.4, "partial": true, "cases": [
            {"name": "a", "arms": {"with": [{"passed": true, "score": 1.0}, {"passed": false, "score": 0.5}],
                                   "without": [{"passed": false, "score": 0.0}]}},
            {"name": "b", "arms": {"with": [{"passed": true, "score": 1.0}, {"passed": true, "score": 0.9}]}}]});
        let e = parse(&v.to_string()).unwrap();
        assert_eq!((e.cases, e.runs, e.pass_rate, e.pass_rate_without), (2, 4, Some(0.75), Some(0.0)));
        assert_eq!((e.failed, e.caveats), (vec!["a".to_string()], vec!["partialRun".to_string()]));
    }

    #[test]
    fn benchmark_ignores_placeholders_and_its_own_summary() {
        let v = json!({"metadata": {"executor_model": "<model-name>"}, "run_summary": {"delta": "+0.99"}, "runs": [
            {"eval_id": 1, "configuration": "with_skill", "result": {"pass_rate": 1.0, "tokens": 900}},
            {"eval_id": 2, "configuration": "with_skill", "result": {"pass_rate": 0.5, "tokens": 1100}},
            {"eval_id": 1, "configuration": "without_skill", "result": {"pass_rate": 0.25}}]});
        let e = parse(&v.to_string()).unwrap();
        assert_eq!((e.pass_rate, e.pass_rate_without, e.tokens), (Some(0.75), Some(0.25), Some(1000.0)));
        assert_eq!(e.model, None);
        assert_eq!(e.caveats, ["modelUnknown", "tokensMayBeCharacters"]);
        assert_eq!(e.failed, ["2"]);
    }

    #[test]
    fn both_grading_spellings_are_read() {
        for key in ["expectations", "assertion_results"] {
            let v = json!({key: [{"text": "x", "passed": true}, {"text": "y", "passed": false}]});
            let e = parse(&v.to_string()).unwrap();
            assert_eq!((e.pass_rate, e.failed), (Some(0.5), vec!["y".to_string()]));
        }
    }

    #[test]
    fn promptfoo_and_junit() {
        let v = json!({"results": {"version": 3, "timestamp": "2026-12-01", "results": [
            {"testIdx": 0, "success": true, "score": 1, "cost": 0.1, "provider": {"id": "p"}},
            {"testIdx": 1, "success": false, "score": 0, "cost": 0.2, "provider": {"id": "p"}, "testCase": {"description": "hard one"}}]}});
        let e = parse(&v.to_string()).unwrap();
        assert_eq!((e.pass_rate, e.failed, e.model), (Some(0.5), vec!["hard one".to_string()], Some("p".into())));
        let xml = r#"<?xml version="1.0"?><testsuites><testsuite><testcase name="a" time="1.5"/><testcase name="b"><failure>no</failure></testcase><testcase name="c"><skipped/></testcase></testsuite></testsuites>"#;
        let e = parse(xml).unwrap();
        assert_eq!((e.runs, e.pass_rate, e.failed), (2, Some(0.5), vec!["b".to_string()]));
    }

    #[test]
    fn unknown_or_empty_files_are_refused() {
        assert_eq!(parse("{}").unwrap_err().code, "evidence.unknownFormat");
        assert_eq!(parse("hello").unwrap_err().code, "evidence.notReadable");
        assert_eq!(parse(r#"{"schemaVersion":1,"cases":[]}"#).unwrap_err().code, "evidence.noRuns");
        assert_eq!(parse("<testsuites/>").unwrap_err().code, "evidence.noRuns");
    }
}
