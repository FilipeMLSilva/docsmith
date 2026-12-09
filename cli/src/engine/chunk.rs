use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    pub file: String,

    pub heading: String,

    pub anchor: String,

    pub heading_path: Vec<String>,
    pub text: String,

    pub chunk_index: usize,
}

impl Chunk {
    pub fn id(&self) -> String {
        if self.anchor.is_empty() {
            format!("{}#L{}", self.file, self.chunk_index)
        } else {
            format!("{}#{}", self.file, self.anchor)
        }
    }
}

struct HeadingFrame {
    level: u8,
    text: String,
}

pub fn chunk_markdown(file: &str, text: &str) -> Vec<Chunk> {
    let mut chunks: Vec<Chunk> = Vec::new();
    let mut stack: Vec<HeadingFrame> = Vec::new();
    let mut anchor_counts: BTreeMap<String, usize> = BTreeMap::new();

    let mut heading = String::new();
    let mut anchor = String::new();
    let mut path: Vec<String> = Vec::new();
    let mut body: Vec<&str> = Vec::new();
    let mut in_fence = false;
    let mut fence_marker: &str = "";

    for line in text.lines() {
        let trimmed = line.trim_start();

        if in_fence {
            body.push(line);
            if trimmed.starts_with(fence_marker) {
                in_fence = false;
            }
            continue;
        }

        if let Some(marker) = fence_open(trimmed) {
            in_fence = true;
            fence_marker = marker;
            body.push(line);
            continue;
        }

        if let Some((level, heading_text)) = parse_heading(line) {
            flush(&mut chunks, file, &heading, &anchor, &path, &body);
            body.clear();

            while stack.last().is_some_and(|frame| frame.level >= level) {
                stack.pop();
            }
            stack.push(HeadingFrame {
                level,
                text: heading_text.clone(),
            });

            path = stack.iter().map(|frame| frame.text.clone()).collect();
            heading = heading_text;
            anchor = unique_anchor(&mut anchor_counts, &slugify(&heading));
            continue;
        }

        body.push(line);
    }
    flush(&mut chunks, file, &heading, &anchor, &path, &body);

    chunks
}

fn flush(
    chunks: &mut Vec<Chunk>,
    file: &str,
    heading: &str,
    anchor: &str,
    path: &[String],
    body: &[&str],
) {
    let text = body.join("\n").trim().to_string();
    if heading.is_empty() && text.is_empty() {
        return;
    }
    let chunk_index = chunks.len();
    chunks.push(Chunk {
        file: file.to_string(),
        heading: heading.to_string(),
        anchor: anchor.to_string(),
        heading_path: path.to_vec(),
        text,
        chunk_index,
    });
}

fn fence_open(trimmed: &str) -> Option<&'static str> {
    if trimmed.starts_with("```") {
        Some("```")
    } else if trimmed.starts_with("~~~") {
        Some("~~~")
    } else {
        None
    }
}

fn parse_heading(line: &str) -> Option<(u8, String)> {
    let trimmed = line.trim_start();
    if !trimmed.starts_with('#') {
        return None;
    }
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }

    let mut heading_text = rest.trim().to_string();
    while heading_text.ends_with('#') {
        heading_text.pop();
    }
    Some((hashes as u8, heading_text.trim().to_string()))
}

fn slugify(heading: &str) -> String {
    let mut out = String::new();
    for ch in heading.chars() {
        if ch.is_alphanumeric() {
            out.extend(ch.to_lowercase());
        } else if ch == ' ' || ch == '-' || ch == '_' {
            out.push('-');
        }
    }
    out.split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn unique_anchor(counts: &mut BTreeMap<String, usize>, base: &str) -> String {
    let base = if base.is_empty() {
        "section".to_string()
    } else {
        base.to_string()
    };
    let count = counts.entry(base.clone()).or_insert(0);
    let anchor = if *count == 0 {
        base.clone()
    } else {
        format!("{base}-{count}")
    };
    *count += 1;
    anchor
}
