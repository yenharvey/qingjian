//! `BridgeGlossFiller` 与 `QjMobileHandle` 共享的释义兜底队列。

use std::collections::{HashSet, VecDeque};

use qingjian_core::{FilledGloss, Language};
use qingjian_predict::exchange;

use crate::ffi::cloud_bridge::gloss::outbound::BridgeGlossOutbound;

/// `BridgeGlossFiller` 与 `QjMobileHandle` 共享的释义兜底队列。
#[derive(Debug, Default)]
pub(crate) struct BridgeGlossState {
    /// 请求体里写的模型名。
    model: String,
    pub(super) pending: VecDeque<(Language, String)>,
    pub(super) seen: HashSet<(Language, String)>,
    /// 已交给宿主、等回复的一批：编号、学习语言、词。只留最新一批，失败的词不再重问（`seen` 里已有）。
    in_flight: Option<(u64, Language, Vec<String>)>,
    next_id: u64,
    pub(super) inbox: Vec<FilledGloss>,
}

impl BridgeGlossState {
    pub(super) fn new(model: String) -> Self {
        Self {
            model,
            ..Self::default()
        }
    }

    /// 取出一批同一学习语言的词（最多 `max_batch` 个），返回 [`BridgeGlossOutbound`] 的 JSON；
    /// 别的语言的词留在队列里等下一批。队列空返回 `None`。
    pub(crate) fn take_request_json(&mut self, max_batch: usize) -> Option<String> {
        let language = self.pending.front()?.0;
        let mut words = Vec::new();
        let mut rest = VecDeque::with_capacity(self.pending.len());
        for (item_language, word) in self.pending.drain(..) {
            if item_language == language && words.len() < max_batch.max(1) {
                words.push(word);
            } else {
                rest.push_back((item_language, word));
            }
        }
        self.pending = rest;
        self.next_id += 1;
        let outbound = BridgeGlossOutbound {
            id: self.next_id,
            body: exchange::gloss_body(&self.model, language, &words).to_string(),
        };
        self.in_flight = Some((self.next_id, language, words));
        serde_json::to_string(&outbound).ok()
    }

    /// 收下宿主拿回的响应原文，解析出的释义放进收件箱，返回条数；编号对不上返回 0。
    pub(crate) fn push_response(&mut self, id: u64, response: &str) -> usize {
        let Some((_, language, words)) = self.in_flight.take_if(|(batch, ..)| *batch == id) else {
            return 0;
        };
        let filled = exchange::gloss_reply(response, language, &words);
        let count = filled.len();
        self.inbox.extend(filled);
        count
    }
}
