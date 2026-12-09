//! `docsmith`: every step of documenting a repo that needs no model. The host agent (Claude, Copilot ...) is
//! the writer; this binary gives it the facts, the plan and the checks. JSON on stdout by default, `--human` for
//! people. No model call and no network, ever. The rules live in `engine`, a vendored copy of the J.O.B.S
//! documentation engine.

mod commands;
mod engine;
mod scan;

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::process::ExitCode;

const USAGE: &str =
    "docsmith: the J.O.B.S documentation engine as an agent skill (no model, no network)

usage:
  docsmith select <repo> [--max N]
  docsmith structure <file>
  docsmith plan <repo|files...> [--repo DIR] [--max N] [--context-chars N] [--changed]
  docsmith check <doc.md> [--repo DIR] [--file PATH]... [--write OUT] [--context-chars N]
  docsmith status <repo>
  docsmith index <docs-dir>
  docsmith search <query...> [--docs DIR] [--limit N]

JSON on stdout by default; add --human for readable text.
exit codes: 0 ok, 1 error, 2 check refused the document";

const VALUE_FLAGS: &[&str] = &[
    "max",
    "context-chars",
    "repo",
    "file",
    "write",
    "limit",
    "docs",
];

pub struct Args {
    pub pos: Vec<String>,
    values: HashMap<String, Vec<String>>,
    bools: HashSet<String>,
}

impl Args {
    fn parse(raw: &[String]) -> Result<Args, String> {
        let mut a = Args {
            pos: Vec::new(),
            values: HashMap::new(),
            bools: HashSet::new(),
        };
        let mut it = raw.iter();
        while let Some(x) = it.next() {
            if let Some(name) = x.strip_prefix("--") {
                if VALUE_FLAGS.contains(&name) {
                    let v = it.next().ok_or(format!("--{name} needs a value"))?;
                    a.values
                        .entry(name.to_string())
                        .or_default()
                        .push(v.clone());
                } else if name == "human" || name == "changed" {
                    a.bools.insert(name.to_string());
                } else {
                    return Err(format!("unknown flag --{name}"));
                }
            } else {
                a.pos.push(x.clone());
            }
        }
        Ok(a)
    }
    pub fn flag(&self, name: &str) -> bool {
        self.bools.contains(name)
    }
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values
            .get(name)
            .and_then(|v| v.last())
            .map(String::as_str)
    }
    pub fn all(&self, name: &str) -> Vec<String> {
        self.values.get(name).cloned().unwrap_or_default()
    }
    pub fn number(&self, name: &str) -> Result<Option<usize>, String> {
        match self.value(name) {
            None => Ok(None),
            Some(v) => v
                .parse()
                .map(Some)
                .map_err(|_| format!("--{name} must be a whole number, got `{v}`")),
        }
    }
}

/// What a command returns: the JSON, the human text and the exit code.
pub struct Out {
    pub json: Value,
    pub human: String,
    pub code: u8,
}

fn run(raw: &[String]) -> Result<(Out, bool), String> {
    let Some((cmd, rest)) = raw.split_first() else {
        return Err(USAGE.to_string());
    };
    if cmd == "--help" || cmd == "-h" || cmd == "help" {
        return Err(USAGE.to_string());
    }
    let args = Args::parse(rest)?;
    let human = args.flag("human");
    let out = match cmd.as_str() {
        "select" => commands::select(&args)?,
        "structure" => commands::structure(&args)?,
        "plan" => commands::plan(&args)?,
        "check" => commands::check(&args)?,
        "status" => commands::status(&args)?,
        "index" => commands::index(&args)?,
        "search" => commands::search(&args)?,
        other => return Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    Ok((out, human))
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    match run(&raw) {
        Ok((out, human)) => {
            if human {
                println!("{}", out.human.trim_end());
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out.json).unwrap_or_default()
                );
            }
            ExitCode::from(out.code)
        }
        Err(message) => {
            if raw.iter().any(|a| a == "--human") {
                eprintln!("{message}");
            } else {
                println!("{}", json!({ "error": message }));
            }
            ExitCode::from(1)
        }
    }
}
