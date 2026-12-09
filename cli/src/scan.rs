//! Walks a repo once and says, for every file that could be documentation material, whether it is worth
//! documenting and why or why not. The rules themselves (`score_path`, tests, generated code, ignored folders,
//! secret shapes) all come from `engine`; this file only adds the reason text.

use std::fs;
use std::path::Path;

use crate::engine::generate::score_path;
use crate::engine::knowledge::{is_generated, is_ignored_dir, is_test, language_of};

pub struct Picked {
    pub path: String,
    pub score: i32,
    pub reason: &'static str,
    pub chars: usize,
}

pub struct Left {
    pub path: String,
    pub reason: &'static str,
}

#[derive(Default)]
pub struct Scan {
    /// Worth documenting, best first (ties by path), the order engine uses.
    pub picked: Vec<Picked>,
    pub excluded: Vec<Left>,
}

const SECRET_SUFFIXES: &[&str] = &[".pem", ".key", ".p12", ".pfx", ".jks", ".kdbx"];

fn secret_shaped_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == ".env"
        || n.starts_with(".env.")
        || n.starts_with("id_rsa")
        || n.starts_with("id_ed25519")
        || SECRET_SUFFIXES.iter().any(|s| n.ends_with(s))
}

fn dir_reason(rel: &str, name: &str) -> Option<&'static str> {
    if name.starts_with('.') {
        return Some("hidden folder");
    }
    let lower = name.to_ascii_lowercase();
    if is_ignored_dir(name) || lower == "vendor" || lower == "node_modules" || lower == "target" {
        return Some("vendored code or build output");
    }
    let probe = format!("{rel}/probe.ts");
    if is_test(&probe) {
        return Some("tests, mocks or fixtures folder");
    }
    if score_path(&probe) <= 0 && score_path("probe.ts") > 0 {
        return Some(
            "folder holds no business logic (utils, config, scripts, migrations, generated)",
        );
    }
    None
}

fn file_reason(rel: &str) -> Option<&'static str> {
    if is_test(rel) {
        return Some("test file");
    }
    if is_generated(rel) {
        return Some("generated code");
    }
    let file = rel.rsplit('/').next().unwrap_or(rel).to_ascii_lowercase();
    let stem = file.rsplit_once('.').map_or(file.as_str(), |(s, _)| s);
    if stem.ends_with(".config") {
        return Some("config file");
    }
    if [".min", ".d", ".stories", ".generated"]
        .iter()
        .any(|n| stem.ends_with(n))
    {
        return Some("declaration, minified or generated file");
    }
    if stem == "index" {
        return Some("index file (re-exports only)");
    }
    if score_path(rel) <= 0 {
        return Some("low-value location (utils, config, types, constants)");
    }
    None
}

fn picked_reason(score: i32) -> &'static str {
    if score >= 6 {
        "in a business-logic or UI folder"
    } else if score >= 2 {
        "UI file type"
    } else {
        "source file"
    }
}

pub fn scan(root: &Path) -> std::io::Result<Scan> {
    let mut out = Scan::default();
    walk(root, root, &mut out)?;
    out.picked
        .sort_by(|a, b| b.score.cmp(&a.score).then(a.path.cmp(&b.path)));
    out.excluded.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn walk(root: &Path, dir: &Path, out: &mut Scan) -> std::io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            if let Some(reason) = dir_reason(&rel, &name) {
                out.excluded.push(Left {
                    path: format!("{rel}/"),
                    reason,
                });
            } else {
                walk(root, &path, out)?;
            }
            continue;
        }
        if secret_shaped_name(&name) {
            out.excluded.push(Left {
                path: rel,
                reason: "secret-shaped file (refused)",
            });
            continue;
        }
        let ext = name
            .rsplit_once('.')
            .map_or("", |(_, e)| e)
            .to_ascii_lowercase();
        if language_of(&rel).is_none() && ext != "html" {
            continue; // not source: documents, data, images
        }
        if let Some(reason) = file_reason(&rel) {
            out.excluded.push(Left { path: rel, reason });
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            out.excluded.push(Left {
                path: rel,
                reason: "not readable UTF-8 text",
            });
            continue;
        };
        if text.trim().is_empty() {
            out.excluded.push(Left {
                path: rel,
                reason: "empty file",
            });
            continue;
        }
        if crate::engine::secrets::contains_probable_secret(&text) {
            out.excluded.push(Left {
                path: rel,
                reason: "secret-shaped content (refused)",
            });
            continue;
        }
        let score = score_path(&rel);
        out.picked.push(Picked {
            path: rel,
            score,
            reason: picked_reason(score),
            chars: text.chars().count(),
        });
    }
    Ok(())
}
