//! The content sources an import of `.index` files alone stands for. An index holds no content, only the addresses of
//! the files to download, so the preview offers its own address as a source (Additional Content > Indexes) instead of
//! saying that nothing can be imported.

use crate::content_index::{raw_file_url, require_https};
use borealis_migrate::{convert_xml, Document};
use serde::Serialize;
use std::collections::BTreeSet;

/// One `.index` of an import and the address it updates from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexSource {
    /// Its file name, without folders.
    pub file_name: String,
    /// Its https address (`info/update/file/@url`); `None` when it names none, so it can't be added.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

struct ParsedIndex {
    file_name: String,
    url: Option<String>,
    /// The indexes it lists, by address and by lower-case name.
    listed_urls: BTreeSet<String>,
    listed_names: BTreeSet<String>,
}

impl ParsedIndex {
    fn read(name: &str, bytes: &[u8]) -> Self {
        let file_name = name.rsplit(['/', '\\']).next().unwrap_or(name).to_string();
        let index = std::str::from_utf8(bytes).ok().and_then(|text| {
            match convert_xml(text, name).document {
                Some(Document::Index(index)) => Some(index),
                _ => None,
            }
        });
        let Some(index) = index else {
            return Self {
                file_name,
                url: None,
                listed_urls: BTreeSet::new(),
                listed_names: BTreeSet::new(),
            };
        };
        let nested = || index.files.iter().filter(|f| f.is_nested_index());
        Self {
            file_name,
            listed_urls: nested().map(|f| raw_file_url(&f.url)).collect(),
            listed_names: nested().map(|f| f.name.to_lowercase()).collect(),
            url: index
                .info
                .update
                .and_then(|u| u.file)
                .map(|f| raw_file_url(&f.url))
                .filter(|url| require_https(url).is_ok()),
        }
    }

    /// `other` is one of the indexes it lists.
    fn lists(&self, other: &Self) -> bool {
        match &other.url {
            Some(url) => self.listed_urls.contains(url),
            None => self.listed_names.contains(&other.file_name.to_lowercase()),
        }
    }
}

/// The indexes that adding `indexes[from]` downloads: the ones it lists, the ones those list, and so on.
fn downloaded_with(indexes: &[ParsedIndex], from: usize) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    if indexes[from].url.is_none() {
        return found;
    }
    let mut open = vec![from];
    while let Some(at) = open.pop() {
        for (i, index) in indexes.iter().enumerate() {
            if indexes[at].lists(index) && found.insert(i) {
                open.push(i);
            }
        }
    }
    found
}

/// The sources the `.index` files in `entries` update from, in order, each address once. One that comes with another of
/// them is left out. Empty when none has a usable address.
pub(crate) fn index_sources(entries: &[(String, Vec<u8>)]) -> Vec<IndexSource> {
    let mut seen = BTreeSet::new();
    let indexes: Vec<ParsedIndex> = entries
        .iter()
        .filter(|(name, _)| name.to_lowercase().ends_with(".index"))
        .map(|(name, bytes)| ParsedIndex::read(name, bytes))
        .filter(|i| i.url.as_ref().is_none_or(|url| seen.insert(url.clone())))
        .collect();
    let with: Vec<BTreeSet<usize>> = (0..indexes.len())
        .map(|i| downloaded_with(&indexes, i))
        .collect();
    // Of indexes that list each other, the first stays.
    let left_out: BTreeSet<usize> = (0..indexes.len())
        .filter(|&i| {
            (0..indexes.len())
                .any(|j| j != i && with[j].contains(&i) && (j < i || !with[i].contains(&j)))
        })
        .collect();
    let sources: Vec<IndexSource> = indexes
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !left_out.contains(i))
        .map(|(_, index)| IndexSource {
            file_name: index.file_name,
            url: index.url,
        })
        .collect();
    if sources.iter().all(|s| s.url.is_none()) {
        return Vec::new();
    }
    sources
}
