pub const LARGE_SOURCE_CHARS: usize = 120_000;

const OUTLINE_SHARE: usize = 5;
const OUTLINE_MAX_CHARS: usize = 12_000;
const OUTLINE_LINE_MAX_CHARS: usize = 160;

const NOTE_RESERVE: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    pub text: String,
    pub shown_chars: usize,
    pub total_chars: usize,
}

impl Excerpt {
    pub fn is_cut(&self) -> bool {
        self.shown_chars < self.total_chars
    }
}

#[derive(Clone, Copy)]
enum Kind<'a> {
    Code,
    Document,
    Structured(&'a crate::engine::structure::Structure),
}

pub fn excerpt_code(text: &str, limit: usize) -> Excerpt {
    excerpt(text, limit, Kind::Code)
}

pub fn excerpt_code_with(
    text: &str,
    limit: usize,
    structure: &crate::engine::structure::Structure,
) -> Excerpt {
    if structure.is_empty() {
        return excerpt_code(text, limit);
    }
    excerpt(text, limit, Kind::Structured(structure))
}

pub fn excerpt_document(text: &str, limit: usize) -> Excerpt {
    excerpt(text, limit, Kind::Document)
}

pub fn group(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn share(lengths: &[usize], total: usize, per_item_max: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..lengths.len()).collect();
    order.sort_by_key(|&i| lengths[i]);
    let mut out = vec![0; lengths.len()];
    let mut remaining = total;
    for (k, &i) in order.iter().enumerate() {
        let fair = remaining / (order.len() - k);
        let give = lengths[i].min(fair).min(per_item_max);
        out[i] = give;
        remaining -= give;
    }
    out
}

fn byte_at(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(b, _)| b)
}

fn head(text: &str, budget: usize) -> &str {
    let end = byte_at(text, budget);
    let cut = &text[..end];
    match cut.rfind('\n') {
        Some(nl) if cut[..nl].chars().count() >= budget / 2 => &text[..=nl],
        _ => cut,
    }
}

const MODIFIERS: &[&str] = &[
    "export",
    "default",
    "declare",
    "abstract",
    "async",
    "pub",
    "pub(crate)",
    "pub(super)",
    "unsafe",
    "const",
    "extern",
    "public",
    "private",
    "protected",
    "internal",
    "static",
    "final",
    "open",
    "override",
    "sealed",
    "data",
    "inline",
    "suspend",
    "fileprivate",
    "mutating",
    "readonly",
    "virtual",
    "partial",
    "annotation",
    "value",
    "companion",
    "case",
    "local",
    "mutable",
];
const ACCESS: &[&str] = &[
    "export",
    "pub",
    "pub(crate)",
    "pub(super)",
    "public",
    "protected",
    "internal",
];
const KEYWORDS: &[&str] = &[
    "function",
    "function*",
    "class",
    "interface",
    "type",
    "enum",
    "def",
    "fn",
    "struct",
    "impl",
    "trait",
    "func",
    "fun",
    "object",
    "protocol",
    "extension",
    "mod",
    "record",
    "namespace",
    "module",
    "mixin",
    "actor",
    "typealias",
    "typedef",
    "contract",
    "library",
    "sub",
    "proc",
    "method",
    "defmodule",
    "defprotocol",
    "defimpl",
    "defp",
    "defn",
    "newtype",
    "instance",
    "package",
    "union",
    "concept",
    "resource",
    "variable",
    "output",
];

fn is_declaration(line: &str) -> bool {
    let indent: usize = line
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum();
    let t = line.trim();
    if indent > 8 || t.is_empty() {
        return false;
    }
    if ["//", "/*", "*", "#", "--", "@"]
        .iter()
        .any(|p| t.starts_with(p))
    {
        return false;
    }
    let mut words = t.split_whitespace().peekable();
    let mut access = false;
    while let Some(w) = words.peek() {
        if MODIFIERS.contains(w) {
            access |= ACCESS.contains(w);
            words.next();
        } else {
            break;
        }
    }
    let Some(first) = words.next() else {
        return false;
    };
    let word = first.split(['(', '<', '{', ':']).next().unwrap_or(first);
    if KEYWORDS.contains(&word) {
        return true;
    }

    access && !t.ends_with(',')
}

fn is_heading(line: &str) -> bool {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&hashes) && t[hashes..].starts_with(' ')
}

fn outline(rest: &str, first_line: usize, budget: usize, kind: Kind) -> String {
    let mut out = String::new();
    let mut more = 0;
    let entries: Vec<String> = match kind {
        Kind::Structured(s) => s
            .decls
            .iter()
            .filter(|d| d.line >= first_line && d.line < first_line + rest.lines().count().max(1))
            .map(|d| {
                format!(
                    "{}\n",
                    crate::engine::structure::decl_line(d).replacen(' ', ": ", 1)
                )
            })
            .collect(),
        _ => rest
            .lines()
            .enumerate()
            .filter(|(_, line)| match kind {
                Kind::Document => is_heading(line),
                _ => is_declaration(line),
            })
            .map(|(i, line)| {
                let mut sig: String = line.trim().chars().take(OUTLINE_LINE_MAX_CHARS).collect();
                if line.trim().chars().count() > OUTLINE_LINE_MAX_CHARS {
                    sig.push_str(" ...");
                }
                format!("L{}: {}\n", first_line + i, sig)
            })
            .collect(),
    };
    for entry in entries {
        if more > 0 || out.chars().count() + entry.chars().count() > budget {
            more += 1;
            continue;
        }
        out.push_str(&entry);
    }
    if more > 0 {
        out.push_str(&format!("... and {more} more\n"));
    }
    out
}

fn excerpt(text: &str, limit: usize, kind: Kind) -> Excerpt {
    let total = text.chars().count();
    if total <= limit {
        return Excerpt {
            text: text.to_string(),
            shown_chars: total,
            total_chars: total,
        };
    }
    let what = match kind {
        Kind::Code | Kind::Structured(_) => ("file", "declarations"),
        Kind::Document => ("document", "headings"),
    };
    let outline_budget = (limit / OUTLINE_SHARE).min(OUTLINE_MAX_CHARS);
    let build = |head_budget: usize| -> (String, usize) {
        let shown = head(text, head_budget);
        let shown_chars = shown.chars().count();
        let first_line = shown.matches('\n').count() + 1;
        let rest = &text[shown.len()..];
        let mut listed = outline(rest, first_line, outline_budget, kind);
        if listed.is_empty() {
            listed = format!("(no {} found in the rest)\n", what.1);
        }
        let mut out = shown.to_string();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!(
            "[Docsmith: the {} continues: {} of {} characters shown; an outline of the rest follows ({}, by line number)]\n{}[Docsmith: end of the outline; the rest of the {} was not shown]\n",
            what.0,
            group(shown_chars),
            group(total),
            what.1,
            listed,
            what.0
        ));
        (out, shown_chars)
    };
    let first_budget = limit.saturating_sub(outline_budget + NOTE_RESERVE);
    let (mut out, mut shown_chars) = build(first_budget);

    let used = out.chars().count();
    if used < limit {
        let wider = first_budget + (limit - used);
        let (o, s) = build(wider);
        if o.chars().count() <= limit {
            (out, shown_chars) = (o, s);
        }
    }
    Excerpt {
        text: out,
        shown_chars,
        total_chars: total,
    }
}
