use std::fs;
use std::path::Path;

use crate::engine::error::DocsError;
use crate::engine::excerpt::{group, share, LARGE_SOURCE_CHARS};
use crate::engine::hash::content_hash;

pub const DEFAULT_MAX_FILES: usize = 12;

pub const SINGLE_FILE_MAX_CHARS: usize = LARGE_SOURCE_CHARS;

pub const MANY_FILES_TOTAL_CHARS: usize = 60_000;

const SKIP_DIRS: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "fixtures",
    "mocks",
    "__mocks__",
    "migrations",
    "generated",
    "scripts",
];

const EXTRA_EXTS: &[&str] = &["html"];
const UI_EXTS: &[&str] = &[
    "tsx", "jsx", "vue", "svelte", "astro", "html", "swift", "dart", "xaml", "razor", "cshtml",
    "heex", "erb",
];
const BUSINESS_DIRS: &[&str] = &[
    "services",
    "service",
    "domain",
    "models",
    "model",
    "usecases",
    "business",
    "logic",
    "core",
    "controllers",
    "handlers",
    "api",
    "features",
    "rules",
    "validators",
    "billing",
    "checkout",
    "orders",
    "pricing",
];
const UI_DIRS: &[&str] = &[
    "components",
    "component",
    "pages",
    "page",
    "views",
    "view",
    "screens",
    "ui",
    "templates",
    "routes",
    "layouts",
    "widgets",
];
const WEAK_DIRS: &[&str] = &["utils", "util", "helpers", "types", "constants", "config"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub text: String,
}

pub fn score_path(path: &str) -> i32 {
    let lower = path.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('/').collect();
    let file = parts.pop().unwrap_or("");
    let Some((stem, ext)) = file.rsplit_once('.') else {
        return 0;
    };

    if crate::engine::knowledge::language_of(&lower).is_none() && !EXTRA_EXTS.contains(&ext) {
        return 0;
    }
    if crate::engine::knowledge::is_test(path) || crate::engine::knowledge::is_generated(path) {
        return 0;
    }
    let noisy = [
        ".test",
        ".spec",
        ".config",
        ".min",
        ".d",
        ".stories",
        ".generated",
    ];
    if noisy.iter().any(|n| stem.ends_with(n)) || stem == "index" || stem.starts_with("test_") {
        return 0;
    }
    if parts.iter().any(|p| {
        SKIP_DIRS.contains(p) || crate::engine::knowledge::is_ignored_dir(p) || p.starts_with('.')
    }) {
        return 0;
    }
    let mut score = 1;
    if parts.iter().any(|p| BUSINESS_DIRS.contains(p)) {
        score += 5;
    }
    if parts.iter().any(|p| UI_DIRS.contains(p)) {
        score += 5;
    }
    if parts.iter().any(|p| WEAK_DIRS.contains(p)) {
        score -= 3;
    }
    if UI_EXTS.contains(&ext) {
        score += 2;
    }
    score
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(i32, String)>) -> Result<(), DocsError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name.starts_with('.')
                || SKIP_DIRS.contains(&name.to_ascii_lowercase().as_str())
                || crate::engine::knowledge::is_ignored_dir(&name)
            {
                continue;
            }
            walk(root, &path, out)?;
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let score = score_path(&relative);
        if score > 0 {
            out.push((score, relative));
        }
    }
    Ok(())
}

pub fn select_sources(
    root: &Path,
    max_files: usize,
    accept: &dyn Fn(&str) -> bool,
) -> Result<(Vec<SourceFile>, usize), DocsError> {
    select_sources_among(root, max_files, accept, None)
}

pub fn select_sources_among(
    root: &Path,
    max_files: usize,
    accept: &dyn Fn(&str) -> bool,
    only: Option<&[String]>,
) -> Result<(Vec<SourceFile>, usize), DocsError> {
    let mut candidates = Vec::new();
    match only {
        None => {
            if root.is_dir() {
                walk(root, root, &mut candidates)?;
            }
        }
        Some(paths) => {
            let mut seen = std::collections::BTreeSet::new();
            for raw in paths {
                let rel = raw.replace('\\', "/");
                let rel = rel.trim_start_matches("./").to_string();
                if rel.is_empty()
                    || rel.starts_with('/')
                    || rel.contains(':')
                    || rel.split('/').any(|p| p == ".." || p.is_empty())
                    || !seen.insert(rel.clone())
                {
                    continue;
                }
                let score = score_path(&rel);
                if score > 0 && root.join(&rel).is_file() {
                    candidates.push((score, rel));
                }
            }
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut files = Vec::new();
    let mut refused = 0;
    for (_, relative) in candidates {
        if files.len() >= max_files {
            break;
        }
        let Ok(text) = fs::read_to_string(root.join(&relative)) else {
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }
        if !accept(&text) {
            refused += 1;
            continue;
        }
        files.push(SourceFile {
            path: relative,
            text,
        });
    }
    Ok((files, refused))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceCut {
    pub path: String,
    pub shown_chars: usize,
    pub total_chars: usize,
}

impl SourceCut {
    pub fn describe(&self) -> String {
        format!(
            "{} ({} of {} characters shown)",
            self.path,
            group(self.shown_chars),
            group(self.total_chars)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratePlan {
    pub files: Vec<String>,
    pub prompt: String,
    pub model_requests: usize,
    pub input_chars: usize,
    pub plan_id: String,

    pub cuts: Vec<SourceCut>,

    pub structure: String,
}

fn file_block(path: &str, text: &str) -> String {
    format!(
        "
--- FILE: {} ---
{}
",
        path, text
    )
}

fn render_prompt(block: &str) -> String {
    let fenced = crate::engine::prompt::fence_untrusted("SOURCE_FILES", block);
    crate::engine::prompt::render_docs_prompt(&fenced)
}

pub fn build_plan(files: &[SourceFile], context_chars: Option<usize>) -> GeneratePlan {
    let (total, per_file) = if files.len() == 1 {
        (SINGLE_FILE_MAX_CHARS, SINGLE_FILE_MAX_CHARS)
    } else {
        (MANY_FILES_TOTAL_CHARS, MANY_FILES_TOTAL_CHARS)
    };

    let block_max =
        (context_chars.map_or(total, |c| c.min(total)) / 5 / files.len().max(1)).min(8_000);
    let structures: Vec<crate::engine::structure::Structure> = files
        .iter()
        .map(|f| crate::engine::structure::extract(&f.path, &f.text))
        .collect();
    let blocks: Vec<String> = files
        .iter()
        .zip(&structures)
        .map(|(f, st)| {
            crate::engine::structure::prompt_block(&f.path, st, STRUCTURE_PROMPT_LINES, block_max)
        })
        .collect();
    let overhead = render_prompt(
        &files
            .iter()
            .zip(&blocks)
            .map(|(f, b)| format!("{}{b}", file_block(&f.path, "")))
            .collect::<String>(),
    )
    .chars()
    .count();
    let block_chars: usize = blocks.iter().map(|b| b.chars().count()).sum();
    let budget = context_chars.map_or(total.saturating_sub(block_chars), |c| {
        total
            .saturating_sub(block_chars)
            .min(c.saturating_sub(overhead))
    });
    let lengths: Vec<usize> = files.iter().map(|f| f.text.chars().count()).collect();
    let allowances = share(&lengths, budget, per_file);
    let mut block = String::new();
    let mut cuts = Vec::new();
    let mut read = Vec::new();
    for (((file, allowance), structure), listed) in
        files.iter().zip(allowances).zip(structures).zip(blocks)
    {
        let sent = crate::engine::excerpt::excerpt_code_with(&file.text, allowance, &structure);
        if sent.is_cut() {
            cuts.push(SourceCut {
                path: file.path.clone(),
                shown_chars: sent.shown_chars,
                total_chars: sent.total_chars,
            });
        }
        block.push_str(&file_block(&file.path, &sent.text));
        if !listed.is_empty() {
            block.push_str(&listed);
        }
        read.push((file.path.clone(), structure));
    }
    let prompt = render_prompt(&block);
    GeneratePlan {
        files: files.iter().map(|f| f.path.clone()).collect(),
        input_chars: prompt.chars().count(),
        model_requests: 1,
        plan_id: content_hash(prompt.as_bytes()),
        prompt,
        cuts,
        structure: crate::engine::structure::markdown_section(&read),
    }
}

const STRUCTURE_PROMPT_LINES: usize = 150;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedDocs {
    pub technical: String,
    pub non_technical: String,
}

fn heading_kind(line: &str) -> Option<bool> {
    let t = line
        .trim()
        .trim_start_matches('#')
        .trim()
        .to_ascii_lowercase();
    if !line.trim_start().starts_with('#') {
        return None;
    }
    let t = t.trim_end_matches(':').trim();
    match t {
        "technical" | "technical documentation" => Some(true),
        "non-technical" | "non technical" | "nontechnical" | "non-technical documentation" => {
            Some(false)
        }
        _ => None,
    }
}

pub fn parse_response(text: &str) -> Result<GeneratedDocs, String> {
    let mut technical = String::new();
    let mut non_technical = String::new();
    let mut current: Option<bool> = None;
    for line in text.lines() {
        if let Some(kind) = heading_kind(line) {
            current = Some(kind);
            continue;
        }
        match current {
            Some(true) => {
                technical.push_str(line);
                technical.push('\n');
            }
            Some(false) => {
                non_technical.push_str(line);
                non_technical.push('\n');
            }
            None => {}
        }
    }
    let (technical, non_technical) = (
        technical.trim().to_string(),
        non_technical.trim().to_string(),
    );
    if technical.is_empty() {
        return Err("the answer had no Technical section".to_string());
    }
    if non_technical.is_empty() {
        return Err("the answer had no Non-technical section".to_string());
    }
    Ok(GeneratedDocs {
        technical,
        non_technical,
    })
}

pub fn render(
    docs: &GeneratedDocs,
    files: &[String],
    cuts: &[SourceCut],
    structure: &str,
) -> String {
    let listed = files
        .iter()
        .map(|f| format!("- `{f}`"))
        .collect::<Vec<_>>()
        .join("\n");
    let partial = if cuts.is_empty() {
        String::new()
    } else {
        format!(
            "> **Partial source:** the model was shown only part of {}; the rest only as an outline of its declarations. Check what this says about the rest by hand.\n\n",
            cuts.iter()
                .map(|c| format!("`{}` ({} of {} characters)", c.path, group(c.shown_chars), group(c.total_chars)))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!(
        "# Generated documentation\n\n\
         Generated with Docsmith, built on the J.O.B.S documentation engine, from {} source file(s), chosen for business logic and UI. Review before sharing.\n\n\
         {partial}<details><summary>Source files used</summary>\n\n{listed}\n\n</details>\n\n\
         ## Technical\n\n{}\n\n## Non-technical\n\n{}\n{}",
        files.len(),
        docs.technical,
        docs.non_technical,
        if structure.is_empty() { String::new() } else { format!("\n{}", structure.trim_end()) + "\n" }
    )
}
