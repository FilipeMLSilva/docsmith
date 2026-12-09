use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::engine::bm25;
use crate::engine::chunk::{chunk_markdown, Chunk};
use crate::engine::error::DocsError;
use crate::engine::hash::content_hash;
use crate::engine::source::{DocRef, DocSource};

const SCHEMA_VERSION: u32 = 1;
const INDEX_FILE_NAME: &str = "docs-index.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FileEntry {
    hash: String,
    chunk_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Persisted {
    schema_version: u32,
    source_id: String,
    last_indexed: Option<String>,
    files: BTreeMap<String, FileEntry>,
    chunks: Vec<Chunk>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReindexPlan {
    pub added: Vec<DocRef>,
    pub changed: Vec<DocRef>,
    pub removed: Vec<String>,
}

impl ReindexPlan {
    pub fn touched_count(&self) -> usize {
        self.added.len() + self.changed.len() + self.removed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.touched_count() == 0
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReindexReport {
    pub indexed_files: usize,
    pub removed_files: usize,
    pub chunk_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocsStatus {
    pub last_indexed: Option<String>,
    pub file_count: usize,
    pub chunk_count: usize,
    pub stale_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    pub file: String,
    pub heading: String,
    pub anchor: String,
    pub heading_path: Vec<String>,
    pub score: f64,
    pub snippet: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VerifyReport {
    pub files_checked: usize,
    pub unindexed_files: Vec<String>,
    pub stale_files: Vec<String>,
    pub removed_files: Vec<String>,
    pub orphan_chunks: usize,
    pub missing_chunks: Vec<String>,
}

impl VerifyReport {
    pub fn ok(&self) -> bool {
        self.unindexed_files.is_empty()
            && self.stale_files.is_empty()
            && self.removed_files.is_empty()
            && self.orphan_chunks == 0
            && self.missing_chunks.is_empty()
    }
}

pub struct DocIndex {
    storage_dir: PathBuf,
    source_id: String,
    last_indexed: Option<String>,
    files: BTreeMap<String, FileEntry>,
    chunks: Vec<Chunk>,
}

impl DocIndex {
    pub fn open(storage_dir: impl Into<PathBuf>, source_id: &str) -> Result<Self, DocsError> {
        let storage_dir = storage_dir.into();
        let path = storage_dir.join(INDEX_FILE_NAME);
        if path.is_file() {
            let raw = fs::read_to_string(&path)?;
            let persisted: Persisted = serde_json::from_str(&raw)?;
            if persisted.schema_version == SCHEMA_VERSION && persisted.source_id == source_id {
                return Ok(Self {
                    storage_dir,
                    source_id: persisted.source_id,
                    last_indexed: persisted.last_indexed,
                    files: persisted.files,
                    chunks: persisted.chunks,
                });
            }
        }
        Ok(Self {
            storage_dir,
            source_id: source_id.to_string(),
            last_indexed: None,
            files: BTreeMap::new(),
            chunks: Vec::new(),
        })
    }

    pub fn save(&self) -> Result<(), DocsError> {
        fs::create_dir_all(&self.storage_dir)?;
        let persisted = Persisted {
            schema_version: SCHEMA_VERSION,
            source_id: self.source_id.clone(),
            last_indexed: self.last_indexed.clone(),
            files: self.files.clone(),
            chunks: self.chunks.clone(),
        };
        let json = serde_json::to_string_pretty(&persisted)?;
        let tmp = self.storage_dir.join(format!("{INDEX_FILE_NAME}.tmp"));
        fs::write(&tmp, json)?;
        fs::rename(&tmp, self.storage_dir.join(INDEX_FILE_NAME))?;
        Ok(())
    }

    pub fn plan(&self, source: &dyn DocSource) -> Result<ReindexPlan, DocsError> {
        let current = source.list()?;
        let mut plan = ReindexPlan::default();
        let mut seen: BTreeSet<String> = BTreeSet::new();

        for doc_ref in &current {
            seen.insert(doc_ref.path.clone());
            match self.files.get(&doc_ref.path) {
                None => plan.added.push(doc_ref.clone()),
                Some(entry) => {
                    let content = source.read(doc_ref)?;
                    if content_hash(content.text.as_bytes()) != entry.hash {
                        plan.changed.push(doc_ref.clone());
                    }
                }
            }
        }
        for path in self.files.keys() {
            if !seen.contains(path) {
                plan.removed.push(path.clone());
            }
        }
        Ok(plan)
    }

    pub fn reindex_incremental(
        &mut self,
        source: &dyn DocSource,
    ) -> Result<ReindexReport, DocsError> {
        let plan = self.plan(source)?;
        self.apply(source, &plan)
    }

    pub fn reindex_full(&mut self, source: &dyn DocSource) -> Result<ReindexReport, DocsError> {
        self.files.clear();
        self.chunks.clear();
        let current = source.list()?;
        let plan = ReindexPlan {
            added: current,
            changed: Vec::new(),
            removed: Vec::new(),
        };
        self.apply(source, &plan)
    }

    fn apply(
        &mut self,
        source: &dyn DocSource,
        plan: &ReindexPlan,
    ) -> Result<ReindexReport, DocsError> {
        let removed: BTreeSet<&str> = plan.removed.iter().map(String::as_str).collect();
        self.chunks
            .retain(|chunk| !removed.contains(chunk.file.as_str()));
        for path in &plan.removed {
            self.files.remove(path);
        }

        for doc_ref in plan.added.iter().chain(plan.changed.iter()) {
            let content = source.read(doc_ref)?;
            let hash = content_hash(content.text.as_bytes());
            self.chunks.retain(|chunk| chunk.file != doc_ref.path);
            let mut new_chunks = chunk_markdown(&doc_ref.path, &content.text);
            let chunk_ids = new_chunks.iter().map(Chunk::id).collect();
            self.chunks.append(&mut new_chunks);
            self.files
                .insert(doc_ref.path.clone(), FileEntry { hash, chunk_ids });
        }

        self.chunks
            .sort_by(|a, b| a.file.cmp(&b.file).then(a.chunk_index.cmp(&b.chunk_index)));

        self.last_indexed = Some(now_iso8601());
        self.save()?;

        Ok(ReindexReport {
            indexed_files: plan.added.len() + plan.changed.len(),
            removed_files: plan.removed.len(),
            chunk_count: self.chunks.len(),
        })
    }

    pub fn status(&self, source: &dyn DocSource) -> Result<DocsStatus, DocsError> {
        let plan = self.plan(source)?;
        Ok(DocsStatus {
            last_indexed: self.last_indexed.clone(),
            file_count: self.files.len(),
            chunk_count: self.chunks.len(),
            stale_count: plan.touched_count(),
        })
    }

    pub fn verify(&self, source: &dyn DocSource) -> Result<VerifyReport, DocsError> {
        let plan = self.plan(source)?;
        let chunk_ids: BTreeSet<String> = self.chunks.iter().map(Chunk::id).collect();
        let orphan_chunks = self
            .chunks
            .iter()
            .filter(|c| !self.files.contains_key(&c.file))
            .count();
        let mut missing_chunks = Vec::new();
        for (path, entry) in &self.files {
            if entry.chunk_ids.iter().any(|id| !chunk_ids.contains(id)) {
                missing_chunks.push(path.clone());
            }
        }
        Ok(VerifyReport {
            files_checked: self.files.len(),
            unindexed_files: plan.added.into_iter().map(|d| d.path).collect(),
            stale_files: plan.changed.into_iter().map(|d| d.path).collect(),
            removed_files: plan.removed,
            orphan_chunks,
            missing_chunks,
        })
    }

    pub fn chunk(&self, file: &str, anchor: &str) -> Option<&Chunk> {
        self.chunks
            .iter()
            .find(|c| c.file == file && c.anchor == anchor)
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn last_indexed(&self) -> Option<&str> {
        self.last_indexed.as_deref()
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        bm25::search(&self.chunks, query, limit)
            .into_iter()
            .map(|(index, score)| {
                let chunk = &self.chunks[index];
                SearchHit {
                    file: chunk.file.clone(),
                    heading: chunk.heading.clone(),
                    anchor: chunk.anchor.clone(),
                    heading_path: chunk.heading_path.clone(),
                    score,
                    snippet: snippet_of(&chunk.text),
                }
            })
            .collect()
    }
}

fn snippet_of(text: &str) -> String {
    const MAX: usize = 240;
    if text.len() <= MAX {
        return text.to_string();
    }
    let mut end = MAX;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

fn now_iso8601() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format_unix_seconds(duration.as_secs())
}

fn format_unix_seconds(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86_400) as i64;
    let secs_of_day = unix_seconds % 86_400;
    let (y, m, d) = civil_from_days(days);
    let hh = secs_of_day / 3600;
    let mm = (secs_of_day % 3600) / 60;
    let ss = secs_of_day % 60;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}
