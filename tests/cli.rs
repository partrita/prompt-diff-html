//! End-to-end CLI tests against the compiled binary (stdout, stderr, exit codes, files).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use prompt_diff_html::VERSION;

const BIN: &str = env!("CARGO_BIN_EXE_prompt-diff-html");

const OLD_TEXT: &str = "# Title\nbe brief\nkeep\n\n## Tools\nuse `a` and `b`\n";
const NEW_TEXT: &str =
    "# Title\nbe thorough\nkeep\n\n## Tools\nuse `a` and `b` and `c`\n\n## Extra\nexample 한글 문장\n";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("pdh_cli_{}_{}_{}", std::process::id(), tag, n));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let target = self.path.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&target, content).unwrap();
        target
    }

    fn write_bytes(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let target = self.path.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&target, bytes).unwrap();
        target
    }

    fn files(old: &str, new: &str) -> TempDir {
        let dir = TempDir::new("files");
        dir.write("old.md", old);
        dir.write("new.md", new);
        dir
    }

    fn pair(&self) -> (String, String) {
        (
            self.path.join("old.md").to_string_lossy().into_owned(),
            self.path.join("new.md").to_string_lossy().into_owned(),
        )
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("binary runs")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn code(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

#[test]
fn version_command() {
    let out = run(&["version"]);
    assert_eq!(code(&out), 0);
    assert_eq!(stdout(&out), format!("prompt-diff-html {}\n", VERSION));
}

#[test]
fn dash_dash_version_flag() {
    let out = run(&["--version"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains(VERSION));
}

#[test]
fn diff_default_format_is_text() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let out = run(&["diff", &old, &new]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.starts_with(&format!("prompt-diff-html {} — diff report", VERSION)));
    assert!(text.contains("[-brief-]{+thorough+}"));
}

#[test]
fn diff_json_format() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let out = run(&["diff", &old, &new, "--format", "json"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.contains("\"growth_exceeded\": false"));
    assert!(text.contains("\"method\": \"heuristic-v1\""));
    assert!(text.starts_with("{\n  \"tool\": \"prompt-diff-html\","));
}

#[test]
fn diff_output_file_writes_and_notes_stderr() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let target = dir.path().join("report.html");
    let out = run(&[
        "diff",
        &old,
        &new,
        "--format",
        "html",
        "--output",
        target.to_str().unwrap(),
    ]);
    assert_eq!(code(&out), 0);
    assert_eq!(stdout(&out), "");
    assert_eq!(stderr(&out).trim(), format!("wrote {}", target.display()));
    let html = fs::read_to_string(&target).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(!html.to_lowercase().contains("<script"));
}

#[test]
fn fail_on_growth_pct_exceeded_exits_1_and_still_writes_report() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let target = dir.path().join("out.json");
    let out = run(&[
        "diff",
        &old,
        &new,
        "--format",
        "json",
        "--fail-on-growth-pct",
        "5",
        "--output",
        target.to_str().unwrap(),
    ]);
    assert_eq!(code(&out), 1);
    let err = stderr(&out);
    assert!(err.contains("exceeds --fail-on-growth-pct 5%"));
    let data = fs::read_to_string(&target).unwrap();
    assert!(data.contains("\"growth_exceeded\": true"));
    assert!(data.contains("\"fail_on_growth_pct\": 5.0"));
}

#[test]
fn fail_on_growth_pct_within_limit_exits_0() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let out = run(&["diff", &old, &new, "--fail-on-growth-pct", "5000"]);
    assert_eq!(code(&out), 0);
    assert!(!stderr(&out).contains("exceeds"));
}

#[test]
fn non_finite_growth_limit_is_exit_2() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let out = run(&["diff", &old, &new, "--fail-on-growth-pct", "nan"]);
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("--fail-on-growth-pct must be a finite number"));
}

#[test]
fn missing_file_is_exit_2() {
    let dir = TempDir::files("hello\n", "hello\n");
    let old = dir.path().join("old.md");
    let out = run(&[
        "diff",
        old.to_str().unwrap(),
        dir.path().join("nope.md").to_str().unwrap(),
    ]);
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("cannot read"));
    assert!(stderr(&out).contains("No such file or directory"));
}

#[test]
fn directory_as_input_is_exit_2() {
    let dir = TempDir::files("hello\n", "hello\n");
    let old = dir.path().join("old.md");
    let out = run(&["diff", old.to_str().unwrap(), dir.path().to_str().unwrap()]);
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("cannot read"));
    assert!(stderr(&out).contains("Is a directory"));
}

#[test]
fn invalid_utf8_is_exit_2() {
    let dir = TempDir::new("utf8");
    let bad = dir.write_bytes("bad.md", b"\xff\xfe\x00bad");
    let good = dir.write("good.md", "ok\n");
    let out = run(&["diff", good.to_str().unwrap(), bad.to_str().unwrap()]);
    assert_eq!(code(&out), 2);
    let err = stderr(&out);
    assert!(err.contains("UTF-8"));
    assert!(err.contains("invalid start byte"));
}

#[test]
fn truncated_utf8_reports_unexpected_end_of_data() {
    let dir = TempDir::new("utf8eof");
    let bad = dir.write_bytes("bad.md", b"abc\xe2\x82");
    let good = dir.write("good.md", "ok\n");
    let out = run(&["diff", good.to_str().unwrap(), bad.to_str().unwrap()]);
    assert_eq!(code(&out), 2);
    let err = stderr(&out);
    assert!(err.contains("can't decode bytes in position 3-4: unexpected end of data"));
}

#[test]
fn unwritable_output_is_exit_2() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let target = dir.path().join("missing-dir").join("report.txt");
    let out = run(&["diff", &old, &new, "--output", target.to_str().unwrap()]);
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("cannot write"));
}

#[test]
fn bad_option_and_missing_args_exit_2() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let pdf = run(&["diff", &old, &new, "--format", "pdf"]);
    assert_eq!(code(&pdf), 2);
    assert!(stderr(&pdf).contains("argument --format: invalid choice: 'pdf'"));
    let missing = run(&["diff", &old]);
    assert_eq!(code(&missing), 2);
    assert!(stderr(&missing).contains("the following arguments are required: NEW_FILE"));
    assert_eq!(code(&run(&[])), 2);
    assert_eq!(code(&run(&["nope"])), 2);
}

#[test]
fn help_screens_exit_0() {
    let top = run(&["--help"]);
    assert_eq!(code(&top), 0);
    assert!(stdout(&top).starts_with("usage: prompt-diff-html"));
    let sub = run(&["diff", "--help"]);
    assert_eq!(code(&sub), 0);
    assert!(stdout(&sub).contains("OLD_FILE"));
    let tok = run(&["tokens", "-h"]);
    assert_eq!(code(&tok), 0);
    assert!(stdout(&tok).contains("--format {text,json}"));
}

#[test]
fn tokens_text_output() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let out = run(&["tokens", &old, &new]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.contains("token estimate (heuristic-v1)"));
    assert!(text.contains("TOTAL"));
    assert!(text.contains(&old) && text.contains(&new));
    assert!(text.contains("heuristic estimate"));
}

#[test]
fn tokens_json_output_and_total() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let out = run(&["tokens", &old, &new, "--format", "json"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.contains("\"tool\": \"prompt-diff-html\""));
    assert!(text.contains("\"files\": ["));
    assert!(text.contains("\"total\": {\n    \"lines\":"));
    assert!(!text.contains("\"path\": \"TOTAL\""));
    assert!(text.contains("\"token_estimate\": {"));
}

#[test]
fn tokens_output_file() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let old = dir.path().join("old.md");
    let target = dir.path().join("tokens.json");
    let out = run(&[
        "tokens",
        old.to_str().unwrap(),
        "--format",
        "json",
        "--output",
        target.to_str().unwrap(),
    ]);
    assert_eq!(code(&out), 0);
    assert!(stderr(&out).contains("wrote"));
    let data = fs::read_to_string(&target).unwrap();
    assert!(data.contains(&old.to_string_lossy().to_string()));
}

#[test]
fn tokens_missing_file_is_exit_2() {
    let dir = TempDir::new("tokensmissing");
    let out = run(&["tokens", dir.path().join("nope.md").to_str().unwrap()]);
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("cannot read"));
}

#[test]
fn tokens_invalid_format_choice_is_exit_2() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let old = dir.path().join("old.md");
    let out = run(&["tokens", old.to_str().unwrap(), "--format", "yaml"]);
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("invalid choice: 'yaml' (choose from text, json)"));
}

#[test]
fn unrecognized_arguments_use_top_level_usage() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let out = run(&["diff", &old, &new, "--bogus"]);
    assert_eq!(code(&out), 2);
    let err = stderr(&out);
    assert!(err.starts_with("usage: prompt-diff-html [-h] [--version] {diff,tokens,version} ...\n"));
    assert!(err.contains("prompt-diff-html: error: unrecognized arguments: --bogus"));
}

#[test]
fn option_equals_form_and_options_anywhere() {
    let dir = TempDir::files(OLD_TEXT, NEW_TEXT);
    let (old, new) = dir.pair();
    let target = dir.path().join("r.json");
    let out = run(&[
        "diff",
        "--format=json",
        &old,
        &new,
        &format!("--output={}", target.display()),
    ]);
    assert_eq!(code(&out), 0);
    assert!(fs::read_to_string(&target).unwrap().starts_with("{\n"));
}

#[test]
fn html_report_is_self_contained_and_escapes_inputs() {
    let dir = TempDir::files(
        "# <script>alert(1)</script>\n\"><img src=x onerror=alert(1)>\n",
        "# ok\nplain & <b>bold</b>\n",
    );
    let (old, new) = dir.pair();
    let out = run(&["diff", &old, &new, "--format", "html"]);
    assert_eq!(code(&out), 0);
    let html = stdout(&out);
    assert!(!html.to_lowercase().contains("<script"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
    assert!(html.contains("prefers-color-scheme: dark"));
    assert!(html.contains("@media (max-width: 860px)"));
    assert!(!html.contains("http://") && !html.contains("https://"));
    assert!(!html.contains("url(") && !html.contains("@import"));
}

#[test]
fn markdown_report_renders_tables_and_fence() {
    let dir = TempDir::files(
        "## a|b\n```\ncode\n```\n",
        "## a|b\n```\ncode ```` here\n```\n",
    );
    let (old, new) = dir.pair();
    let out = run(&["diff", &old, &new, "--format", "markdown"]);
    assert_eq!(code(&out), 0);
    let md = stdout(&out);
    assert!(md.starts_with("# Prompt diff report\n"));
    assert!(md.contains("a\\|b"));
    assert!(md.contains("\n`````text\n"));
    assert!(md.contains(&format!("Generated by `prompt-diff-html` {}.", VERSION)));
}

#[test]
fn growth_gate_reported_in_text_and_markdown() {
    let dir = TempDir::files("hello world foo bar", "hello world foo bar baz qux");
    let (old, new) = dir.pair();
    let text = run(&["diff", &old, &new, "--fail-on-growth-pct", "1"]);
    assert_eq!(code(&text), 1);
    assert!(stdout(&text).contains("exceeds --fail-on-growth-pct 1% -> EXCEEDED (exit 1)"));
    let md = run(&[
        "diff",
        &old,
        &new,
        "--fail-on-growth-pct",
        "1000",
        "--format",
        "markdown",
    ]);
    assert_eq!(code(&md), 0);
    assert!(stdout(&md).contains("within 1000% limit — ok"));
}
