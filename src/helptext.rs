//! Verbatim `--help` texts and usage lines (argparse wording from v0.1.0).

pub const TOP_USAGE: &str = "usage: prompt-diff-html [-h] [--version] {diff,tokens,version} ...\n";

pub const TOP_HELP: &str = r#"usage: prompt-diff-html [-h] [--version] {diff,tokens,version} ...

Side-by-side diff reports for system prompts and Markdown documents: section
and line changes, inline highlights and heuristic token deltas.

positional arguments:
  {diff,tokens,version}
    diff                compare two prompt/Markdown files and render a diff
                        report
    tokens              estimate token counts for one or more files
    version             print the version and exit

options:
  -h, --help            show this help message and exit
  --version             show program's version number and exit
"#;

pub const DIFF_USAGE: &str = "usage: prompt-diff-html diff [-h] [--format {html,markdown,json,text}]\n                             [--output FILE] [--fail-on-growth-pct N]\n                             OLD_FILE NEW_FILE\n";

pub const DIFF_HELP: &str = r#"usage: prompt-diff-html diff [-h] [--format {html,markdown,json,text}]
                             [--output FILE] [--fail-on-growth-pct N]
                             OLD_FILE NEW_FILE

positional arguments:
  OLD_FILE              older version (baseline)
  NEW_FILE              newer version (candidate)

options:
  -h, --help            show this help message and exit
  --format {html,markdown,json,text}
                        output format (default: text)
  --output FILE         write the report to FILE instead of stdout
  --fail-on-growth-pct N
                        exit 1 when estimated token growth exceeds N percent
"#;

pub const TOKENS_USAGE: &str = "usage: prompt-diff-html tokens [-h] [--format {text,json}] [--output FILE]\n                               FILE [FILE ...]\n";

pub const TOKENS_HELP: &str = r#"usage: prompt-diff-html tokens [-h] [--format {text,json}] [--output FILE]
                               FILE [FILE ...]

positional arguments:
  FILE                  text/markdown files to measure

options:
  -h, --help            show this help message and exit
  --format {text,json}  output format (default: text)
  --output FILE         write the report to FILE instead of stdout
"#;

pub const VERSION_USAGE: &str = "usage: prompt-diff-html version [-h]\n";

pub const VERSION_HELP: &str = r#"usage: prompt-diff-html version [-h]

options:
  -h, --help  show this help message and exit
"#;
