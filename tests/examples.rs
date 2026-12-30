//! Bundled demo checks: committed examples/ outputs must reproduce byte-for-byte with
//! the Rust binary and match the documented figures.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use prompt_diff_html::VERSION;

const BIN: &str = env!("CARGO_BIN_EXE_prompt-diff-html");
const OUTPUTS: [&str; 4] = ["diff.html", "diff.md", "diff.json", "diff.txt"];
const INPUTS: [&str; 3] = ["run_demo.sh", "system_v1.md", "system_v2.md"];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn examples() -> PathBuf {
    root().join("examples")
}

#[test]
fn run_demo_reproduces_committed_examples() {
    let work = std::env::temp_dir().join(format!("pdh_demo_{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join("examples")).unwrap();
    fs::create_dir_all(work.join("out")).unwrap();
    for name in INPUTS {
        fs::copy(examples().join(name), work.join("examples").join(name)).unwrap();
    }
    let output = Command::new("bash")
        .arg(work.join("examples").join("run_demo.sh"))
        .env("PROMPT_DIFF_HTML_BIN", BIN)
        .env("PROMPT_DIFF_DEMO_OUT", work.join("out"))
        .output()
        .expect("bash available");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "demo failed: {stdout}\n{stderr}");
    assert!(stdout.contains("examples regenerated"));
    for name in OUTPUTS {
        let fresh = fs::read_to_string(work.join("out").join(name)).unwrap();
        let committed = fs::read_to_string(examples().join(name)).unwrap();
        assert_eq!(
            fresh, committed,
            "{name} is stale — rerun examples/run_demo.sh"
        );
    }
    let _ = fs::remove_dir_all(&work);
}

#[test]
fn committed_json_report_summary() {
    let data = fs::read_to_string(examples().join("diff.json")).unwrap();
    assert!(data.contains("\"path\": \"examples/system_v1.md\""));
    assert!(data.contains("\"path\": \"examples/system_v2.md\""));
    assert!(data.contains("\"lines_added\": 10,"));
    assert!(data.contains("\"lines_removed\": 1,"));
    assert!(data.contains("\"lines_modified\": 4,"));
    assert!(data.contains("\"fail_on_growth_pct\": null,"));
    assert!(data.contains("\"growth_exceeded\": false,"));
    assert!(data.contains("\"method\": \"heuristic-v1\""));
    assert!(data.contains("\"version\": \"0.2.0\""));
    // fenced code block inside Tools must NOT become its own section
    assert!(!data.contains("\"heading\": \"# example only"));
    assert!(data.contains("\"old_spans\": ["));
    assert!(data.contains("\"new_spans\": ["));
}

#[test]
fn committed_text_report_contents() {
    let text = fs::read_to_string(examples().join("diff.txt")).unwrap();
    let prefix = format!("prompt-diff-html {} — diff report\n", VERSION);
    assert!(text.starts_with(&prefix));
    assert!(text.contains("tokens* : 329 -> 466 (+137, +41.6%)"));
    assert!(text.contains("lines   : +10 added · -1 removed · ~4 modified · 31 unchanged"));
    assert!(text.contains("sections: 1 added · 0 removed · 5 modified · 1 unchanged"));
    assert!(text.contains("~ Be concise and [-brief-]{+thorough+}."));
    assert!(text.contains("~ 한국어로 질문하면 [-친절-]{+정중+}하게"));
    assert!(text.contains("heuristic estimate"));
    assert!(!text.contains("gate"));
}

#[test]
fn committed_markdown_report_contents() {
    let md = fs::read_to_string(examples().join("diff.md")).unwrap();
    assert!(md.starts_with("# Prompt diff report\n"));
    assert!(md.contains("| File | `examples/system_v1.md` | `examples/system_v2.md` | |"));
    assert!(md.contains("| Tokens (heuristic*) | 329 | 466 | +137 (+41.6%) |"));
    assert!(md.contains("| added | 2 | Output Format |"));
    assert!(md.contains("[-brief-]{+thorough+}"));
}

#[test]
fn committed_html_report_is_self_contained() {
    let html = fs::read_to_string(examples().join("diff.html")).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.trim_end().ends_with("</html>"));
    assert!(!html.to_lowercase().contains("<script"));
    assert!(!html.to_lowercase().contains("<link"));
    assert!(!html.contains("http://") && !html.contains("https://"));
    assert!(html.contains("prefers-color-scheme: dark"));
    assert!(html.contains("<del>brief</del>") && html.contains("<ins>thorough</ins>"));
    assert!(html.contains("class=\"row modified\""));
    assert!(html.contains("heuristic-v1"));
    assert_eq!(html.matches("<div class=\"row ").count(), 46);
}

#[test]
fn version_command_matches_cargo_version() {
    let out = Command::new(BIN).arg("version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("prompt-diff-html {}\n", VERSION)
    );
}
