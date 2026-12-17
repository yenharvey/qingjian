//! 挂入 `Engine` 的非阻塞释义兜底桥接实现。

use std::sync::{Arc, Mutex, PoisonError};

use qingjian_core::{FilledGloss, GlossFiller, Language};

use crate::ffi::cloud_bridge::gloss::state::BridgeGlossState;

/// 释义去重缓存上限，避免长会话无限增长。
const MAX_SEEN_GLOSSES: usize = 2048;

/// 挂入 `Engine` 的非阻塞释义兜底桥接实现。
pub(crate) struct BridgeGlossFiller {
    state: Arc<Mutex<BridgeGlossState>>,
}

impl BridgeGlossFiller {
    /// `model` 写进请求体的模型名。
    pub(crate) fn new(model: String) -> (Self, Arc<Mutex<BridgeGlossState>>) {
        let state = Arc::new(Mutex::new(BridgeGlossState::new(model)));
        (
            Self {
                state: Arc::clone(&state),
            },
            state,
        )
    }
}

impl GlossFiller for BridgeGlossFiller {
    fn request(&mut self, language: Language, word: &str) {
        let trimmed = word.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (language, trimmed.to_owned());
        if guard.seen.contains(&key) {
            return;
        }
        if guard.seen.len() >= MAX_SEEN_GLOSSES {
            guard.seen.clear();
        }
        guard.seen.insert(key.clone());
        if guard.pending.len() >= 128 {
            guard.pending.pop_front();
        }
        guard.pending.push_back(key);
    }

    fn poll(&mut self) -> Vec<FilledGloss> {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut guard.inbox)
    }
}
