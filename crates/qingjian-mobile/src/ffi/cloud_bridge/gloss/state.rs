//! `BridgeGlossFiller` 与 `QjMobileHandle` 共享的释义兜底队列。

use std::collections::{HashSet, VecDeque};

use qingjian_core::{FilledGloss, Language};

use crate::ffi::cloud_bridge::gloss::request::BridgeGlossRequestJson;

/// `BridgeGlossFiller` 与 `QjMobileHandle` 共享的释义兜底队列。
#[derive(Debug, Default)]
pub(crate) struct BridgeGlossState {
    pub(super) pending: VecDeque<(Language, String)>,
    pub(super) seen: HashSet<(Language, String)>,
    pub(super) inbox: Vec<FilledGloss>,
}

impl BridgeGlossState {
    pub(crate) fn take_batch_json(&mut self, max_batch: usize) -> Option<String> {
        if self.pending.is_empty() || max_batch == 0 {
            return None;
        }
        let count = self.pending.len().min(max_batch);
        let mut batch = Vec::with_capacity(count);
        for _ in 0..count {
            if let Some((language, word)) = self.pending.pop_front() {
                batch.push(BridgeGlossRequestJson {
                    language: language.code(),
                    word,
                });
            }
        }
        serde_json::to_string(&batch).ok()
    }

    pub(crate) fn push_results(&mut self, results: Vec<FilledGloss>) {
        self.inbox.extend(results);
    }
}
