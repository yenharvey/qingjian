//! `BridgePredictor` 与 `QjMobileHandle` 共享的队列状态。

use std::collections::VecDeque;

use qingjian_core::{Prediction, PredictionRequest};
use qingjian_predict::exchange;

use crate::ffi::cloud_bridge::prediction::outbound::BridgePredictionOutbound;

/// 结果收件箱最多留几条；引擎每次轮询都会取空，留多了也是过期结果。
const MAX_INBOX: usize = 8;

/// `BridgePredictor` 与 `QjMobileHandle` 共享的队列状态。
#[derive(Debug, Default)]
pub(crate) struct BridgePredictorState {
    /// 请求体里写的模型名。
    model: String,
    pub(super) pending: Option<PredictionRequest>,
    pub(super) cancelled: bool,
    /// 已交给宿主、等回复的请求；解析回复要用它的上文与本地候选，只留最新一条。
    in_flight: Option<PredictionRequest>,
    pub(super) inbox: VecDeque<Prediction>,
}

impl BridgePredictorState {
    pub(super) fn new(model: String) -> Self {
        Self {
            model,
            ..Self::default()
        }
    }

    /// 取出待发请求（[`BridgePredictionOutbound`] 的 JSON）或 `{"cancelled":true}`；没有返回 `None`。
    pub(crate) fn take_outbound_json(&mut self) -> Option<String> {
        if let Some(request) = self.pending.take() {
            self.cancelled = false;
            let outbound = BridgePredictionOutbound {
                seq: request.sequence,
                manual: request.manual,
                body: exchange::prediction_body(&self.model, &request).to_string(),
            };
            self.in_flight = Some(request);
            return serde_json::to_string(&outbound).ok();
        }
        if self.cancelled {
            self.cancelled = false;
            self.in_flight = None;
            return Some(r#"{"cancelled":true}"#.to_owned());
        }
        None
    }

    /// 收下宿主拿回的响应原文；序号对不上（已被更新的请求顶掉）或响应里没有正文时返回 `false`。
    pub(crate) fn push_response(&mut self, seq: u64, response: &str) -> bool {
        let Some(request) = self.in_flight.take_if(|request| request.sequence == seq) else {
            return false;
        };
        let Some(reply) = exchange::prediction_reply(response, &request) else {
            return false;
        };
        if self.inbox.len() >= MAX_INBOX {
            self.inbox.pop_front();
        }
        self.inbox.push_back(Prediction {
            sequence: seq,
            words: reply.words,
            sentence: reply.sentence,
        });
        true
    }
}
