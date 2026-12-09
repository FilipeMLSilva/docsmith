use std::collections::BTreeMap;

use crate::engine::chunk::Chunk;

const K1: f64 = 1.5;
const B: f64 = 0.75;

pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            current.extend(ch.to_lowercase());
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

struct Document {
    term_freq: BTreeMap<String, usize>,
    length: usize,
}

fn document_text(chunk: &Chunk) -> String {
    let mut text = chunk.heading_path.join(" ");
    if !text.is_empty() {
        text.push(' ');
    }
    text.push_str(&chunk.text);
    text
}

fn build_documents(chunks: &[Chunk]) -> Vec<Document> {
    chunks
        .iter()
        .map(|chunk| {
            let tokens = tokenize(&document_text(chunk));
            let mut term_freq: BTreeMap<String, usize> = BTreeMap::new();
            for token in &tokens {
                *term_freq.entry(token.clone()).or_insert(0) += 1;
            }
            let length = tokens.len();
            Document { term_freq, length }
        })
        .collect()
}

pub fn search(chunks: &[Chunk], query: &str, limit: usize) -> Vec<(usize, f64)> {
    let query_terms = tokenize(query);
    if query_terms.is_empty() || chunks.is_empty() {
        return Vec::new();
    }

    let documents = build_documents(chunks);
    let n = documents.len() as f64;
    let avg_len = if documents.is_empty() {
        0.0
    } else {
        documents.iter().map(|d| d.length as f64).sum::<f64>() / n
    };

    let mut doc_freq: BTreeMap<&str, usize> = BTreeMap::new();
    for term in &query_terms {
        let df = documents
            .iter()
            .filter(|d| d.term_freq.contains_key(term))
            .count();
        doc_freq.insert(term.as_str(), df);
    }

    let mut scored: Vec<(usize, f64)> = Vec::new();
    for (index, doc) in documents.iter().enumerate() {
        let mut score = 0.0;
        for term in &query_terms {
            let freq = *doc.term_freq.get(term).unwrap_or(&0);
            if freq == 0 {
                continue;
            }
            let df = *doc_freq.get(term.as_str()).unwrap_or(&0) as f64;
            let idf = ((n - df + 0.5) / (df + 0.5) + 1.0).ln();
            let len_norm = if avg_len > 0.0 {
                doc.length as f64 / avg_len
            } else {
                1.0
            };
            let freq = freq as f64;
            score += idf * (freq * (K1 + 1.0)) / (freq + K1 * (1.0 - B + B * len_norm));
        }
        if score > 0.0 {
            scored.push((index, score));
        }
    }

    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| chunks[a.0].file.cmp(&chunks[b.0].file))
            .then_with(|| a.0.cmp(&b.0))
    });
    scored.truncate(limit);
    scored
}
