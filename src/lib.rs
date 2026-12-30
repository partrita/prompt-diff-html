//! prompt-diff-html — side-by-side diff reports for system prompts and Markdown
//! documents (sections, line changes, inline highlights, heuristic token deltas),
//! pure Rust.

pub mod casefold_table;
pub mod cli;
pub mod diffing;
pub mod difflib;
pub mod helptext;
pub mod html_css;
pub mod json;
pub mod pyfmt;
pub mod pytext;
pub mod render_common;
pub mod render_html;
pub mod render_json;
pub mod render_markdown;
pub mod render_text;
pub mod report;
pub mod sections;
pub mod tokens;

/// Crate version (kept in sync with `Cargo.toml`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// CLI tool name used in help, reports and error messages.
pub const TOOL_NAME: &str = "prompt-diff-html";
