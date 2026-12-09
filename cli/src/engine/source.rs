use std::fs;
use std::path::{Path, PathBuf};

use crate::engine::error::DocsError;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DocRef {
    pub path: String,
}

pub struct DocContent {
    pub text: String,
}

pub trait DocSource {
    fn source_id(&self) -> &str;

    fn list(&self) -> Result<Vec<DocRef>, DocsError>;

    fn read(&self, doc_ref: &DocRef) -> Result<DocContent, DocsError>;
}

const SKIP_DIRS: &[&str] = &["node_modules", "target", "dist", "vendor"];

pub struct LocalMarkdownSource {
    root: PathBuf,
}

impl LocalMarkdownSource {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl DocSource for LocalMarkdownSource {
    fn source_id(&self) -> &str {
        "local-markdown"
    }

    fn list(&self) -> Result<Vec<DocRef>, DocsError> {
        let mut out = Vec::new();
        if self.root.is_dir() {
            walk(&self.root, &self.root, &mut out)?;
        }
        out.sort();
        Ok(out)
    }

    fn read(&self, doc_ref: &DocRef) -> Result<DocContent, DocsError> {
        let full = self.root.join(&doc_ref.path);
        let text = fs::read_to_string(&full)?;
        Ok(DocContent { text })
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<DocRef>) -> Result<(), DocsError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();

        if path.is_dir() {
            if name.starts_with('.') || SKIP_DIRS.contains(&name.as_ref()) {
                continue;
            }
            walk(root, &path, out)?;
            continue;
        }

        let is_markdown = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| {
                ext.eq_ignore_ascii_case("md")
                    || ext.eq_ignore_ascii_case("markdown")
                    || ext.eq_ignore_ascii_case("mdx")
            })
            .unwrap_or(false);
        if !is_markdown {
            continue;
        }

        let relative = path.strip_prefix(root).unwrap_or(&path);
        let relative = relative.to_string_lossy().replace('\\', "/");
        out.push(DocRef { path: relative });
    }
    Ok(())
}
