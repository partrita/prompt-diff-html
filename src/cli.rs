//! Command-line interface for prompt-diff-html (argparse-compatible behaviour:
//! same options, help texts, error messages and exit codes as v0.1.0).
//! Deliberate difference: long options must be spelled out in full (argparse's
//! unambiguous-prefix abbreviation is not supported).

use std::fs;
use std::io::Write;

use crate::helptext::{
    DIFF_HELP, DIFF_USAGE, TOKENS_HELP, TOKENS_USAGE, TOP_HELP, TOP_USAGE, VERSION_HELP,
    VERSION_USAGE,
};
use crate::json::{dump_pretty, JsonValue};
use crate::pyfmt::{comma, fmt_g};
use crate::pytext::{ljust_chars, rjust_chars};
use crate::render_html::render_html;
use crate::render_json::render_json;
use crate::render_markdown::render_markdown;
use crate::render_text::render_text;
use crate::report::{build_report, TOOL_NAME};
use crate::sections::normalize_text;
use crate::tokens::{text_stats, token_estimate_info, DocStats, TOKEN_DISCLAIMER, TOKEN_METHOD};
use crate::VERSION;

pub const EXIT_OK: i32 = 0;
pub const EXIT_GROWTH_EXCEEDED: i32 = 1;
pub const EXIT_ERROR: i32 = 2;

const FORMATS: &[&str] = &["html", "markdown", "json", "text"];
const TOKEN_FORMATS: &[&str] = &["text", "json"];

struct CliError(String);

enum SubFlow {
    Help(&'static str),
    Error { msg: String },
    Unrecognized(Vec<String>),
}

#[derive(Default)]
struct DiffArgs {
    old: String,
    new: String,
    format: Option<String>,
    output: Option<String>,
    limit: Option<f64>,
}

#[derive(Default)]
struct TokensArgs {
    files: Vec<String>,
    format: Option<String>,
    output: Option<String>,
}

fn is_negative_number(tok: &str) -> bool {
    // argparse `_negative_number_matcher = ^-\d+$|^-\d*\.\d+$`
    let Some(body) = tok.strip_prefix('-') else {
        return false;
    };
    if !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    if let Some((int_part, frac)) = body.split_once('.') {
        return int_part.bytes().all(|b| b.is_ascii_digit())
            && !frac.is_empty()
            && frac.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

fn looks_like_option(tok: &str) -> bool {
    tok.starts_with('-') && tok != "-" && !is_negative_number(tok) && !tok.contains(' ')
}

/// Python `float(text)` for CLI arguments.
fn parse_py_float(text: &str) -> Option<f64> {
    let trimmed =
        text.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c));
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let (negative, body) = if let Some(rest) = lower.strip_prefix('+') {
        (false, rest)
    } else if let Some(rest) = lower.strip_prefix('-') {
        (true, rest)
    } else {
        (false, lower.as_str())
    };
    if body == "inf" || body == "infinity" {
        return Some(if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if body == "nan" {
        return Some(if negative { -f64::NAN } else { f64::NAN });
    }
    let chars: Vec<char> = body.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let mut digits_seen = 0usize;
    let mut cleaned = String::new();
    if negative {
        cleaned.push('-');
    }
    let mut last_was_digit = false;
    while i < n {
        let c = chars[i];
        if c.is_ascii_digit() {
            cleaned.push(c);
            digits_seen += 1;
            last_was_digit = true;
            i += 1;
        } else if c == '_' {
            if !last_was_digit || i + 1 >= n || !chars[i + 1].is_ascii_digit() {
                return None;
            }
            last_was_digit = false;
            i += 1;
        } else {
            break;
        }
    }
    if i < n && chars[i] == '.' {
        cleaned.push('.');
        i += 1;
        last_was_digit = false;
        while i < n {
            let c = chars[i];
            if c.is_ascii_digit() {
                cleaned.push(c);
                digits_seen += 1;
                last_was_digit = true;
                i += 1;
            } else if c == '_' {
                if !last_was_digit || i + 1 >= n || !chars[i + 1].is_ascii_digit() {
                    return None;
                }
                last_was_digit = false;
                i += 1;
            } else {
                break;
            }
        }
    }
    if digits_seen == 0 {
        return None;
    }
    if i < n && (chars[i] == 'e' || chars[i] == 'E') {
        cleaned.push('e');
        i += 1;
        if i < n && (chars[i] == '+' || chars[i] == '-') {
            cleaned.push(chars[i]);
            i += 1;
        }
        let mut exp_digits = 0usize;
        let mut exp_last_digit = false;
        while i < n {
            let c = chars[i];
            if c.is_ascii_digit() {
                cleaned.push(c);
                exp_digits += 1;
                exp_last_digit = true;
                i += 1;
            } else if c == '_' {
                if !exp_last_digit || i + 1 >= n || !chars[i + 1].is_ascii_digit() {
                    return None;
                }
                exp_last_digit = false;
                i += 1;
            } else {
                break;
            }
        }
        if exp_digits == 0 {
            return None;
        }
    }
    if i != n {
        return None;
    }
    cleaned.parse::<f64>().ok()
}

fn os_error_text(err: &std::io::Error) -> String {
    match err.raw_os_error() {
        Some(2) => "No such file or directory".to_string(),
        Some(13) => "Permission denied".to_string(),
        Some(21) => "Is a directory".to_string(),
        Some(20) => "Not a directory".to_string(),
        Some(36) => "File name too long".to_string(),
        _ => err.to_string(),
    }
}

/// Validate UTF-8 like CPython's decoder and format its UnicodeDecodeError text.
fn decode_utf8(bytes: &[u8]) -> Result<&str, String> {
    let mut i = 0usize;
    let n = bytes.len();
    while i < n {
        let b = bytes[i];
        if b < 0x80 {
            i += 1;
            continue;
        }
        let (need, second_lo, second_hi) = match b {
            0xC2..=0xDF => (2usize, 0x80u8, 0xBFu8),
            0xE0 => (3, 0xA0, 0xBF),
            0xE1..=0xEC => (3, 0x80, 0xBF),
            0xED => (3, 0x80, 0x9F),
            0xEE..=0xEF => (3, 0x80, 0xBF),
            0xF0 => (4, 0x90, 0xBF),
            0xF1..=0xF3 => (4, 0x80, 0xBF),
            0xF4 => (4, 0x80, 0x8F),
            _ => {
                return Err(format!(
                    "'utf-8' codec can't decode byte 0x{:02x} in position {}: invalid start byte",
                    b, i
                ));
            }
        };
        let mut consumed = 1usize;
        let mut bad = false;
        while consumed < need {
            let idx = i + consumed;
            if idx >= n {
                // truncated sequence: report the consumed prefix
                let end = n;
                return Err(format_utf8_error(bytes, i, end, "unexpected end of data"));
            }
            let c = bytes[idx];
            let ok = if consumed == 1 {
                c >= second_lo && c <= second_hi
            } else {
                (0x80..=0xBF).contains(&c)
            };
            if !ok {
                bad = true;
                break;
            }
            consumed += 1;
        }
        if bad {
            let end = i + consumed;
            return Err(format_utf8_error(
                bytes,
                i,
                end,
                "invalid continuation byte",
            ));
        }
        i += need;
    }
    Ok(std::str::from_utf8(bytes).unwrap_or(""))
}

fn format_utf8_error(bytes: &[u8], start: usize, end: usize, reason: &str) -> String {
    if end - start <= 1 {
        format!(
            "'utf-8' codec can't decode byte 0x{:02x} in position {}: {}",
            bytes[start], start, reason
        )
    } else {
        format!(
            "'utf-8' codec can't decode bytes in position {}-{}: {}",
            start,
            end - 1,
            reason
        )
    }
}

fn read_text(path: &str) -> Result<String, CliError> {
    let bytes = fs::read(path)
        .map_err(|err| CliError(format!("cannot read {}: {}", path, os_error_text(&err))))?;
    let text = decode_utf8(&bytes)
        .map_err(|msg| CliError(format!("cannot decode {} as UTF-8: {}", path, msg)))?;
    Ok(text.to_string())
}

fn emit(text: &str, output: &Option<String>) -> Result<(), CliError> {
    match output {
        Some(path) => {
            fs::write(path, text.as_bytes()).map_err(|err| {
                CliError(format!("cannot write {}: {}", path, os_error_text(&err)))
            })?;
            eprintln!("wrote {}", path);
            Ok(())
        }
        None => {
            let mut stdout = std::io::stdout();
            let _ = stdout.write_all(text.as_bytes());
            let _ = stdout.flush();
            Ok(())
        }
    }
}

fn render_tokens_text(stats: &[DocStats], total: &DocStats) -> String {
    let mut path_width = 4usize.max("FILE".chars().count());
    for item in stats {
        path_width = path_width.max(item.path.chars().count());
    }
    let mut out: Vec<String> = vec![
        format!(
            "{} {} — token estimate ({})",
            TOOL_NAME, VERSION, TOKEN_METHOD
        ),
        format!(
            "{}  {}  {}  {}  {}",
            ljust_chars("FILE", path_width),
            rjust_chars("LINES", 7),
            rjust_chars("CHARS", 8),
            rjust_chars("WORDS", 8),
            rjust_chars("TOKENS*", 9)
        ),
        format!(
            "{}  {}  {}  {}  {}",
            "-".repeat(path_width),
            "-".repeat(7),
            "-".repeat(8),
            "-".repeat(8),
            "-".repeat(9)
        ),
    ];
    for item in stats {
        out.push(format!(
            "{}  {}  {}  {}  {}",
            ljust_chars(&item.path, path_width),
            rjust_chars(&comma(item.lines as i64), 7),
            rjust_chars(&comma(item.chars as i64), 8),
            rjust_chars(&comma(item.words as i64), 8),
            rjust_chars(&comma(item.tokens), 9)
        ));
    }
    out.push(format!(
        "{}  {}  {}  {}  {}",
        ljust_chars("TOTAL", path_width),
        rjust_chars(&comma(total.lines as i64), 7),
        rjust_chars(&comma(total.chars as i64), 8),
        rjust_chars(&comma(total.words as i64), 8),
        rjust_chars(&comma(total.tokens), 9)
    ));
    out.push(format!("* {}", TOKEN_DISCLAIMER));
    out.join("\n") + "\n"
}

fn stats_json(item: &DocStats) -> JsonValue {
    JsonValue::obj(vec![
        ("path", JsonValue::str(&item.path)),
        ("lines", JsonValue::Int(item.lines as i64)),
        ("chars", JsonValue::Int(item.chars as i64)),
        ("words", JsonValue::Int(item.words as i64)),
        ("tokens", JsonValue::Int(item.tokens)),
    ])
}

fn total_json(total: &DocStats) -> JsonValue {
    JsonValue::obj(vec![
        ("lines", JsonValue::Int(total.lines as i64)),
        ("chars", JsonValue::Int(total.chars as i64)),
        ("words", JsonValue::Int(total.words as i64)),
        ("tokens", JsonValue::Int(total.tokens)),
    ])
}

fn render_tokens_json(stats: &[DocStats], total: &DocStats) -> String {
    let payload = JsonValue::obj(vec![
        ("tool", JsonValue::str(TOOL_NAME)),
        ("version", JsonValue::str(VERSION)),
        (
            "files",
            JsonValue::Array(stats.iter().map(stats_json).collect()),
        ),
        ("total", total_json(total)),
        ("token_estimate", token_estimate_info()),
    ]);
    dump_pretty(&payload) + "\n"
}

fn cmd_tokens(args: &TokensArgs) -> i32 {
    let mut stats: Vec<DocStats> = Vec::new();
    for path in &args.files {
        let text = match read_text(path) {
            Ok(t) => t,
            Err(err) => return cli_error(&err.0),
        };
        let norm = normalize_text(&text);
        stats.push(text_stats(path, &norm));
    }
    let mut total = DocStats {
        path: "TOTAL".to_string(),
        lines: 0,
        chars: 0,
        words: 0,
        tokens: 0,
    };
    for item in &stats {
        total.lines += item.lines;
        total.chars += item.chars;
        total.words += item.words;
        total.tokens += item.tokens;
    }
    let rendered = if args.format.as_deref() == Some("json") {
        render_tokens_json(&stats, &total)
    } else {
        render_tokens_text(&stats, &total)
    };
    match emit(&rendered, &args.output) {
        Ok(()) => EXIT_OK,
        Err(err) => cli_error(&err.0),
    }
}

fn cmd_diff(args: &DiffArgs) -> i32 {
    let limit = args.limit;
    if let Some(value) = limit {
        if !value.is_finite() {
            eprintln!(
                "{}: error: --fail-on-growth-pct must be a finite number",
                TOOL_NAME
            );
            return EXIT_ERROR;
        }
    }
    let old_text = match read_text(&args.old) {
        Ok(t) => t,
        Err(err) => return cli_error(&err.0),
    };
    let new_text = match read_text(&args.new) {
        Ok(t) => t,
        Err(err) => return cli_error(&err.0),
    };
    let report = build_report(&args.old, &old_text, &args.new, &new_text, limit);
    let rendered = match args.format.as_deref().unwrap_or("text") {
        "html" => render_html(&report),
        "markdown" => render_markdown(&report),
        "json" => render_json(&report),
        _ => render_text(&report),
    };
    if let Err(err) = emit(&rendered, &args.output) {
        return cli_error(&err.0);
    }
    if report.growth_exceeded {
        let limit_value = limit.unwrap_or(0.0);
        eprintln!(
            "{}: token growth {:+.2}% exceeds --fail-on-growth-pct {}%",
            TOOL_NAME,
            report.growth_pct,
            fmt_g(limit_value)
        );
        return EXIT_GROWTH_EXCEEDED;
    }
    EXIT_OK
}

fn cli_error(message: &str) -> i32 {
    eprintln!("{}: error: {}", TOOL_NAME, message);
    EXIT_ERROR
}

fn invalid_choice(option: &str, value: &str, choices: &[&str]) -> SubFlow {
    SubFlow::Error {
        msg: format!(
            "argument {}: invalid choice: '{}' (choose from {})",
            option,
            value,
            choices.join(", ")
        ),
    }
}

/// Fetch the value of a long option requiring one argument.
fn take_value(
    args: &[String],
    i: usize,
    inline: Option<&str>,
    name: &str,
) -> Result<(String, usize), SubFlow> {
    if let Some(v) = inline {
        return Ok((v.to_string(), i + 1));
    }
    match args.get(i + 1) {
        Some(next) if !looks_like_option(next) => Ok((next.clone(), i + 2)),
        _ => Err(SubFlow::Error {
            msg: format!("argument {}: expected one argument", name),
        }),
    }
}

fn split_inline<'a>(tok: &'a str, name: &str) -> Option<Option<&'a str>> {
    if tok == name {
        return Some(None);
    }
    if let Some(rest) = tok.strip_prefix(name) {
        if let Some(value) = rest.strip_prefix('=') {
            return Some(Some(value));
        }
    }
    None
}

fn parse_diff(args: &[String]) -> Result<DiffArgs, SubFlow> {
    let mut out = DiffArgs::default();
    let mut positionals: Vec<String> = Vec::new();
    let mut unrecognized: Vec<String> = Vec::new();
    let mut after_dd = false;
    let mut i = 0usize;
    while i < args.len() {
        let tok = args[i].as_str();
        if after_dd {
            positionals.push(tok.to_string());
            i += 1;
            continue;
        }
        if tok == "--" {
            after_dd = true;
            i += 1;
            continue;
        }
        if tok == "-h" || tok == "--help" {
            return Err(SubFlow::Help(DIFF_HELP));
        }
        // argparse: a token containing a space is never treated as an option
        let opt_ok = !tok.contains(' ');
        if let (true, Some(inline)) = (opt_ok, split_inline(tok, "--format")) {
            let (value, next) = take_value(args, i, inline, "--format")?;
            if !FORMATS.contains(&value.as_str()) {
                return Err(invalid_choice("--format", &value, FORMATS));
            }
            out.format = Some(value);
            i = next;
            continue;
        }
        if let (true, Some(inline)) = (opt_ok, split_inline(tok, "--output")) {
            let (value, next) = take_value(args, i, inline, "--output")?;
            out.output = Some(value);
            i = next;
            continue;
        }
        if let (true, Some(inline)) = (opt_ok, split_inline(tok, "--fail-on-growth-pct")) {
            let (value, next) = take_value(args, i, inline, "--fail-on-growth-pct")?;
            match parse_py_float(&value) {
                Some(v) => out.limit = Some(v),
                None => {
                    return Err(SubFlow::Error {
                        msg: format!(
                            "argument --fail-on-growth-pct: invalid float value: '{}'",
                            value
                        ),
                    });
                }
            }
            i = next;
            continue;
        }
        if looks_like_option(tok) {
            unrecognized.push(tok.to_string());
            i += 1;
            continue;
        }
        positionals.push(tok.to_string());
        i += 1;
    }
    if positionals.len() < 2 {
        let names = ["OLD_FILE", "NEW_FILE"];
        let missing: Vec<&str> = names[positionals.len()..].to_vec();
        return Err(SubFlow::Error {
            msg: format!(
                "the following arguments are required: {}",
                missing.join(", ")
            ),
        });
    }
    if positionals.len() > 2 {
        unrecognized.extend(positionals[2..].iter().cloned());
        positionals.truncate(2);
    }
    if !unrecognized.is_empty() {
        return Err(SubFlow::Unrecognized(unrecognized));
    }
    out.old = positionals[0].clone();
    out.new = positionals[1].clone();
    Ok(out)
}

fn parse_tokens(args: &[String]) -> Result<TokensArgs, SubFlow> {
    let mut out = TokensArgs::default();
    let mut positionals: Vec<String> = Vec::new();
    let mut unrecognized: Vec<String> = Vec::new();
    let mut after_dd = false;
    let mut i = 0usize;
    while i < args.len() {
        let tok = args[i].as_str();
        if after_dd {
            positionals.push(tok.to_string());
            i += 1;
            continue;
        }
        if tok == "--" {
            after_dd = true;
            i += 1;
            continue;
        }
        if tok == "-h" || tok == "--help" {
            return Err(SubFlow::Help(TOKENS_HELP));
        }
        let opt_ok = !tok.contains(' ');
        if let (true, Some(inline)) = (opt_ok, split_inline(tok, "--format")) {
            let (value, next) = take_value(args, i, inline, "--format")?;
            if !TOKEN_FORMATS.contains(&value.as_str()) {
                return Err(invalid_choice("--format", &value, TOKEN_FORMATS));
            }
            out.format = Some(value);
            i = next;
            continue;
        }
        if let (true, Some(inline)) = (opt_ok, split_inline(tok, "--output")) {
            let (value, next) = take_value(args, i, inline, "--output")?;
            out.output = Some(value);
            i = next;
            continue;
        }
        if looks_like_option(tok) {
            unrecognized.push(tok.to_string());
            i += 1;
            continue;
        }
        positionals.push(tok.to_string());
        i += 1;
    }
    if positionals.is_empty() {
        return Err(SubFlow::Error {
            msg: "the following arguments are required: FILE".to_string(),
        });
    }
    if !unrecognized.is_empty() {
        return Err(SubFlow::Unrecognized(unrecognized));
    }
    out.files = positionals;
    Ok(out)
}

fn parse_version_sub(args: &[String]) -> Result<(), SubFlow> {
    let mut unrecognized: Vec<String> = Vec::new();
    let mut after_dd = false;
    for tok in args {
        if after_dd {
            unrecognized.push(tok.clone());
            continue;
        }
        if tok == "--" {
            after_dd = true;
            continue;
        }
        if tok == "-h" || tok == "--help" {
            return Err(SubFlow::Help(VERSION_HELP));
        }
        unrecognized.push(tok.clone());
    }
    if !unrecognized.is_empty() {
        return Err(SubFlow::Unrecognized(unrecognized));
    }
    Ok(())
}

fn top_error(msg: &str) -> i32 {
    eprintln!("{}{}: error: {}", TOP_USAGE, TOOL_NAME, msg);
    EXIT_ERROR
}

fn sub_error(usage: &str, prog: &str, msg: &str) -> i32 {
    eprintln!("{}{}: error: {}", usage, prog, msg);
    EXIT_ERROR
}

pub fn run(args: &[String]) -> i32 {
    let mut top_unrecognized: Vec<String> = Vec::new();
    let mut i = 0usize;
    let mut command: Option<&str> = None;
    while i < args.len() {
        let tok = args[i].as_str();
        if tok == "-h" || tok == "--help" {
            print!("{}", TOP_HELP);
            let _ = std::io::stdout().flush();
            return EXIT_OK;
        }
        if tok == "--version" {
            println!("{} {}", TOOL_NAME, VERSION);
            return EXIT_OK;
        }
        if tok == "--" {
            i += 1;
            if i < args.len() {
                command = Some(args[i].as_str());
                i += 1;
            }
            break;
        }
        if looks_like_option(tok) {
            top_unrecognized.push(tok.to_string());
            i += 1;
            continue;
        }
        command = Some(tok);
        i += 1;
        break;
    }
    let Some(command) = command else {
        return top_error("the following arguments are required: command");
    };
    let rest = &args[i..];
    match command {
        "diff" => match parse_diff(rest) {
            Ok(parsed) => {
                if !top_unrecognized.is_empty() {
                    return top_error(&format!(
                        "unrecognized arguments: {}",
                        top_unrecognized.join(" ")
                    ));
                }
                cmd_diff(&parsed)
            }
            Err(flow) => handle_flow(flow, DIFF_USAGE, "prompt-diff-html diff", &top_unrecognized),
        },
        "tokens" => match parse_tokens(rest) {
            Ok(parsed) => {
                if !top_unrecognized.is_empty() {
                    return top_error(&format!(
                        "unrecognized arguments: {}",
                        top_unrecognized.join(" ")
                    ));
                }
                cmd_tokens(&parsed)
            }
            Err(flow) => handle_flow(
                flow,
                TOKENS_USAGE,
                "prompt-diff-html tokens",
                &top_unrecognized,
            ),
        },
        "version" => match parse_version_sub(rest) {
            Ok(()) => {
                if !top_unrecognized.is_empty() {
                    return top_error(&format!(
                        "unrecognized arguments: {}",
                        top_unrecognized.join(" ")
                    ));
                }
                println!("{} {}", TOOL_NAME, VERSION);
                EXIT_OK
            }
            Err(flow) => handle_flow(
                flow,
                VERSION_USAGE,
                "prompt-diff-html version",
                &top_unrecognized,
            ),
        },
        other => top_error(&format!(
            "argument command: invalid choice: '{}' (choose from diff, tokens, version)",
            other
        )),
    }
}

fn handle_flow(flow: SubFlow, usage: &str, prog: &str, top_unrecognized: &[String]) -> i32 {
    match flow {
        SubFlow::Help(text) => {
            print!("{}", text);
            let _ = std::io::stdout().flush();
            EXIT_OK
        }
        SubFlow::Error { msg } => sub_error(usage, prog, &msg),
        SubFlow::Unrecognized(mut extras) => {
            let mut all = top_unrecognized.to_vec();
            all.append(&mut extras);
            top_error(&format!("unrecognized arguments: {}", all.join(" ")))
        }
    }
}
