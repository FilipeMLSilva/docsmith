use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::engine::content_hash;
use crate::engine::generate::{
    build_plan, parse_response, render, score_path, select_sources_among, GeneratedDocs,
    SourceFile, DEFAULT_MAX_FILES,
};
use crate::engine::index::DocIndex;
use crate::engine::knowledge::is_ignored_dir;
use crate::engine::secrets::contains_probable_secret;
use crate::engine::source::LocalMarkdownSource;
use crate::engine::structure::{self, STRUCTURE_HEADING};
use serde_json::{json, Map, Value};

use crate::scan::scan;
use crate::{Args, Out};

const MARKER: &str = "<!-- docsmith-sources:";
const COST_NOTE: &str = "characters and request count only; no price is invented, the host agent's own plan decides what it costs";

fn ok(json: Value, human: String) -> Result<Out, String> {
    Ok(Out {
        json,
        human,
        code: 0,
    })
}

fn io(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn repo_dir(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path);
    if p.is_dir() {
        Ok(p)
    } else {
        Err(format!("`{path}` is not a folder"))
    }
}

/// A path as the engine keys it: relative to `root`, forward slashes.
fn relative(root: &Path, raw: &str) -> String {
    let p = Path::new(raw);
    let rel = if p.is_absolute() {
        p.strip_prefix(root).unwrap_or(p).to_path_buf()
    } else {
        p.to_path_buf()
    };
    rel.to_string_lossy()
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string()
}

// ---------------------------------------------------------------- select

pub fn select(args: &Args) -> Result<Out, String> {
    let root = repo_dir(args.pos.first().ok_or("select needs a repo folder")?)?;
    let max = args.number("max")?.unwrap_or(DEFAULT_MAX_FILES);
    let s = scan(&root).map_err(io)?;
    let total = s.picked.len();
    let selected: Vec<Value> = s
        .picked
        .iter()
        .take(max)
        .map(|p| json!({"path": p.path, "score": p.score, "reason": p.reason, "chars": p.chars}))
        .collect();
    let excluded: Vec<Value> = s
        .excluded
        .iter()
        .map(|e| json!({"path": e.path, "reason": e.reason}))
        .collect();
    let mut human = format!(
        "Worth documenting ({} of {total} candidates):\n",
        selected.len()
    );
    for p in s.picked.iter().take(max) {
        human.push_str(&format!("  {:>2}  {}  ({})\n", p.score, p.path, p.reason));
    }
    if total > max {
        human.push_str(&format!(
            "  ... {} more candidates; raise --max\n",
            total - max
        ));
    }
    human.push_str(&format!("\nExcluded ({}):\n", s.excluded.len()));
    for e in &s.excluded {
        human.push_str(&format!("  {}  ({})\n", e.path, e.reason));
    }
    ok(
        json!({"repo": root.to_string_lossy().replace('\\', "/"), "max": max, "candidates": total,
               "selected": selected, "more_candidates": total.saturating_sub(max), "excluded": excluded}),
        human,
    )
}

// ------------------------------------------------------------- structure

pub fn structure(args: &Args) -> Result<Out, String> {
    let file = args.pos.first().ok_or("structure needs a file")?;
    let text = fs::read_to_string(file).map_err(|e| format!("cannot read `{file}`: {e}"))?;
    if contains_probable_secret(&text) {
        return Err(format!("`{file}` has secret-shaped content: refused"));
    }
    let norm = file.replace('\\', "/");
    let s = structure::extract(&norm, &text);
    let decls: Vec<Value> = s
        .decls
        .iter()
        .map(|d| {
            json!({"line": d.line, "kind": d.kind, "name": d.name, "member": d.member,
                   "relations": d.relations.iter().map(|(r, t)| json!({"relation": r.word(), "target": t})).collect::<Vec<_>>()})
        })
        .collect();
    let human = if s.is_empty() {
        format!("{norm}: nothing read (unknown language or no declarations)")
    } else {
        let mut h = format!("{norm} ({})\n", s.language.as_deref().unwrap_or("source"));
        for d in &s.decls {
            h.push_str(&format!("  {}\n", structure::decl_line(d)));
        }
        h
    };
    ok(
        json!({"file": norm, "language": s.language, "declarations": decls}),
        human,
    )
}

// ------------------------------------------------------------------ plan

fn load_files(root: &Path, paths: &[String]) -> Result<(Vec<SourceFile>, Vec<String>), String> {
    let (files, _) = select_sources_among(
        root,
        paths.len().max(1),
        &|t| !contains_probable_secret(t),
        Some(paths),
    )
    .map_err(io)?;
    let kept: BTreeSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
    let dropped = paths
        .iter()
        .filter(|p| !kept.contains(p.as_str()))
        .cloned()
        .collect();
    Ok((files, dropped))
}

pub fn plan(args: &Args) -> Result<Out, String> {
    if args.pos.is_empty() {
        return Err("plan needs a repo folder or files".into());
    }
    let context = args.number("context-chars")?;
    let (files, dropped, refused) = if args.pos.len() == 1
        && Path::new(&args.pos[0]).is_dir()
        && args.value("repo").is_none()
    {
        let root = PathBuf::from(&args.pos[0]);
        if args.flag("changed") {
            let st = status_of(&root)?;
            let (f, d) = load_files(&root, &st.changed)?;
            (f, d, 0)
        } else {
            let max = args.number("max")?.unwrap_or(DEFAULT_MAX_FILES);
            let (f, refused) =
                select_sources_among(&root, max, &|t| !contains_probable_secret(t), None)
                    .map_err(io)?;
            (f, Vec::new(), refused)
        }
    } else {
        let root = match args.value("repo") {
            Some(r) => repo_dir(r)?,
            None => PathBuf::from("."),
        };
        let paths: Vec<String> = args.pos.iter().map(|p| relative(&root, p)).collect();
        let (f, d) = load_files(&root, &paths)?;
        (f, d, 0)
    };
    if files.is_empty() {
        let note = if args.flag("changed") {
            "no documented file has changed: nothing to refresh"
        } else {
            "no file to document (nothing worth documenting, or all refused)"
        };
        return ok(
            json!({"files": [], "request_count": 0, "input_chars": 0, "dropped": dropped, "refused_secret_shaped": refused, "note": note}),
            note.to_string(),
        );
    }
    let p = build_plan(&files, context);
    let read: Vec<Value> = files
        .iter()
        .map(|f| {
            let total = f.text.chars().count();
            let cut = p.cuts.iter().find(|c| c.path == f.path);
            json!({"path": f.path, "total_chars": total,
                   "read": if cut.is_some() { "excerpt with outline" } else { "whole file" },
                   "shown_chars": cut.map_or(total, |c| c.shown_chars)})
        })
        .collect();
    let human = format!(
        "Plan {}: {} file(s), {} request(s), {} input characters ({COST_NOTE}).\n{}\n{}\nSkipped: {} dropped, {} secret-shaped.\n\n{}",
        p.plan_id,
        p.files.len(),
        p.model_requests,
        p.input_chars,
        p.files.iter().map(|f| format!("  {f}")).collect::<Vec<_>>().join("\n"),
        p.cuts.iter().map(|c| format!("  cut: {}", c.describe())).collect::<Vec<_>>().join("\n"),
        dropped.len(),
        refused,
        p.prompt
    );
    ok(
        json!({"files": p.files, "read": read,
               "cost": {"input_chars": p.input_chars, "request_count": p.model_requests, "note": COST_NOTE},
               "plan_id": p.plan_id, "dropped": dropped, "refused_secret_shaped": refused,
               "structure": p.structure, "prompt": p.prompt}),
        human,
    )
}

// ----------------------------------------------------------------- check

/// The doc as the agent wrote it, without what Docsmith adds (structure section, source record).
fn strip_added(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if line.trim() == STRUCTURE_HEADING {
            break;
        }
        if line.trim_start().starts_with(MARKER) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// `- `path`` lines of a previously rendered document's "Source files used" block.
fn header_files(text: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.contains("<summary>Source files used</summary>") {
            inside = true;
        } else if line.contains("</details>") {
            inside = false;
        } else if inside {
            if let Some(p) = line
                .trim()
                .strip_prefix("- `")
                .and_then(|l| l.strip_suffix('`'))
            {
                files.push(p.to_string());
            }
        }
    }
    files
}

pub fn check(args: &Args) -> Result<Out, String> {
    let doc = args.pos.first().ok_or("check needs a document")?;
    let text = fs::read_to_string(doc).map_err(|e| format!("cannot read `{doc}`: {e}"))?;
    let refuse = |errors: Vec<String>| -> Result<Out, String> {
        let human = format!("REFUSED:\n  {}", errors.join("\n  "));
        Ok(Out {
            json: json!({"ok": false, "errors": errors}),
            human,
            code: 2,
        })
    };
    let body = strip_added(&text);
    let halves: GeneratedDocs = match parse_response(&body) {
        Ok(h) => h,
        Err(e) => return refuse(vec![e]),
    };
    let root = match args.value("repo") {
        Some(r) => repo_dir(r)?,
        None => PathBuf::from("."),
    };
    let mut paths: Vec<String> = args
        .all("file")
        .iter()
        .map(|p| relative(&root, p))
        .collect();
    if paths.is_empty() {
        paths = header_files(&body);
    }
    let mut warnings = Vec::new();
    if paths.is_empty() {
        warnings.push("no source files named (--file or a Source files block): status cannot track this document".to_string());
    }
    let mut errors = Vec::new();
    let mut files = Vec::new();
    for p in &paths {
        let full = root.join(p);
        match fs::read_to_string(&full) {
            Err(_) => errors.push(format!("`{p}` cannot be read under {}", root.display())),
            Ok(_) if score_path(p) <= 0 => {
                errors.push(format!(
                    "`{p}` is not a file worth documenting (test, config, generated or vendored)"
                ));
            }
            Ok(t) if contains_probable_secret(&t) => errors.push(format!(
                "`{p}` has secret-shaped content: never document a refused file"
            )),
            Ok(t) => files.push(SourceFile {
                path: p.clone(),
                text: t,
            }),
        }
    }
    if !errors.is_empty() {
        return refuse(errors);
    }
    let p = build_plan(&files, args.number("context-chars")?);
    let mut rendered = render(&halves, &p.files, &p.cuts, &p.structure);
    if !files.is_empty() {
        let mut m = Map::new();
        for f in &files {
            let bytes = fs::read(root.join(&f.path)).map_err(io)?;
            m.insert(f.path.clone(), Value::String(content_hash(&bytes)));
        }
        rendered.push_str(&format!("\n{MARKER} {} -->\n", Value::Object(m)));
    }
    let mut written = Value::Null;
    if let Some(out) = args.value("write") {
        if let Some(dir) = Path::new(out).parent() {
            fs::create_dir_all(dir).map_err(io)?;
        }
        fs::write(out, &rendered).map_err(|e| format!("cannot write `{out}`: {e}"))?;
        written = json!(out);
    }
    ok(
        json!({"ok": true, "technical_chars": halves.technical.chars().count(),
               "non_technical_chars": halves.non_technical.chars().count(),
               "files": p.files, "partial_source": p.cuts.iter().map(|c| c.describe()).collect::<Vec<_>>(),
               "warnings": warnings, "written": written, "rendered": rendered}),
        rendered,
    )
}

// ---------------------------------------------------------------- status

struct Status {
    docs: Vec<Value>,
    changed: Vec<String>,
    missing: Vec<String>,
    fresh: usize,
    undocumented: Vec<String>,
}

fn find_docs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !(name.starts_with('.')
                || is_ignored_dir(&name)
                || ["vendor", "node_modules", "target", "dist"].contains(&name.as_str()))
            {
                find_docs(&path, out);
            }
        } else if name.to_ascii_lowercase().ends_with(".md") {
            out.push(path);
        }
    }
}

fn status_of(root: &Path) -> Result<Status, String> {
    let mut docs_found = Vec::new();
    find_docs(root, &mut docs_found);
    let mut st = Status {
        docs: Vec::new(),
        changed: Vec::new(),
        missing: Vec::new(),
        fresh: 0,
        undocumented: Vec::new(),
    };
    let mut tracked: BTreeSet<String> = BTreeSet::new();
    let mut changed: BTreeSet<String> = BTreeSet::new();
    for d in docs_found {
        let Ok(text) = fs::read_to_string(&d) else {
            continue;
        };
        let Some(at) = text.find(MARKER) else {
            continue;
        };
        let rest = &text[at + MARKER.len()..];
        let Some(end) = rest.find("-->") else {
            continue;
        };
        let Ok(Value::Object(m)) = serde_json::from_str::<Value>(rest[..end].trim()) else {
            continue;
        };
        let doc_rel = relative(root, &d.to_string_lossy());
        let mut entries = Vec::new();
        for (path, hash) in &m {
            tracked.insert(path.clone());
            let state = match fs::read(root.join(path)) {
                Err(_) => {
                    st.missing.push(path.clone());
                    "missing"
                }
                Ok(b) if Some(content_hash(&b).as_str()) == hash.as_str() => {
                    st.fresh += 1;
                    "fresh"
                }
                Ok(_) => {
                    changed.insert(path.clone());
                    "changed"
                }
            };
            entries.push(json!({"path": path, "state": state}));
        }
        st.docs.push(json!({"doc": doc_rel, "files": entries}));
    }
    st.changed = changed.into_iter().collect();
    st.missing.sort();
    st.missing.dedup();
    let s = scan(root).map_err(io)?;
    st.undocumented = s
        .picked
        .iter()
        .filter(|p| !tracked.contains(&p.path))
        .map(|p| p.path.clone())
        .collect();
    Ok(st)
}

pub fn status(args: &Args) -> Result<Out, String> {
    let root = repo_dir(args.pos.first().ok_or("status needs a repo folder")?)?;
    let st = status_of(&root)?;
    let tracked = st.fresh + st.changed.len() + st.missing.len();
    let summary = if st.docs.is_empty() {
        format!(
            "all new: no document written yet, {} file(s) worth documenting",
            st.undocumented.len()
        )
    } else {
        format!(
            "{} of {tracked} documented file(s) changed since their document was written; {} fresh, {} missing, {} not yet documented",
            st.changed.len(), st.fresh, st.missing.len(), st.undocumented.len()
        )
    };
    let mut human = format!("{summary}\n");
    for (title, list) in [
        ("Refresh (changed)", &st.changed),
        ("Missing (source deleted)", &st.missing),
        ("Not yet documented", &st.undocumented),
    ] {
        if !list.is_empty() {
            human.push_str(&format!("\n{title}:\n"));
            for p in list {
                human.push_str(&format!("  {p}\n"));
            }
        }
    }
    ok(
        json!({"summary": summary, "documents": st.docs, "refresh": st.changed, "missing": st.missing,
               "fresh_count": st.fresh, "undocumented": st.undocumented}),
        human,
    )
}

// ---------------------------------------------------------- index/search

const INDEX_DIR: &str = ".docsmith";

fn open_index(dir: &Path) -> Result<DocIndex, String> {
    DocIndex::open(dir.join(INDEX_DIR), "local-markdown").map_err(io)
}

pub fn index(args: &Args) -> Result<Out, String> {
    let dir = repo_dir(args.pos.first().ok_or("index needs a docs folder")?)?;
    let source = LocalMarkdownSource::new(&dir);
    let mut idx = open_index(&dir)?;
    let before = idx.plan(&source).map_err(io)?;
    let report = idx.reindex_incremental(&source).map_err(io)?;
    let paths = |v: &[crate::engine::DocRef]| v.iter().map(|d| d.path.clone()).collect::<Vec<_>>();
    let json = json!({"indexed_files": report.indexed_files, "removed_files": report.removed_files,
        "chunk_count": report.chunk_count, "added": paths(&before.added), "changed": paths(&before.changed),
        "removed": before.removed, "unchanged_files": idx.file_count().saturating_sub(report.indexed_files),
        "index": dir.join(INDEX_DIR).join("docs-index.json").to_string_lossy().replace('\\', "/")});
    let human = format!(
        "indexed {} file(s) ({} added, {} changed), removed {}, {} chunks; untouched files were not re-read",
        report.indexed_files, before.added.len(), before.changed.len(), report.removed_files, report.chunk_count
    );
    ok(json, human)
}

pub fn search(args: &Args) -> Result<Out, String> {
    if args.pos.is_empty() {
        return Err("search needs a query".into());
    }
    let query = args.pos.join(" ");
    let dir = match args.value("docs") {
        Some(d) => repo_dir(d)?,
        None if Path::new("docs").is_dir() => PathBuf::from("docs"),
        None => PathBuf::from("."),
    };
    if !dir.join(INDEX_DIR).join("docs-index.json").is_file() {
        return Err(format!(
            "no index in `{}`: run `docsmith index {}` first",
            dir.display(),
            dir.display()
        ));
    }
    let idx = open_index(&dir)?;
    let stale = idx
        .status(&LocalMarkdownSource::new(&dir))
        .map_err(io)?
        .stale_count;
    let hits = idx.search(&query, args.number("limit")?.unwrap_or(5));
    let list: Vec<Value> = hits
        .iter()
        .map(|h| json!({"file": h.file, "heading": h.heading, "citation": format!("{}#{}", h.file, h.anchor),
                        "heading_path": h.heading_path, "score": h.score, "snippet": h.snippet}))
        .collect();
    let mut human = String::new();
    if stale > 0 {
        human.push_str(&format!(
            "(index is stale for {stale} file(s): run docsmith index)\n"
        ));
    }
    for h in &hits {
        human.push_str(&format!(
            "[{}#{}] {}\n  {}\n",
            h.file,
            h.anchor,
            h.heading_path.join(" > "),
            h.snippet
        ));
    }
    if hits.is_empty() {
        human.push_str("no match\n");
    }
    ok(
        json!({"query": query, "stale_files": stale, "hits": list}),
        human,
    )
}
