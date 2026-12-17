//! `BridgePredictor` 与 `QjMobileHandle` 共享的队列状态。

use std::collections::VecDeque;

use qingjian_core::{Prediction, PredictionRequest};

use crate::ffi::cloud_bridge::prediction::request::BridgePredictionRequestJson;

/// `BridgePredictor` 与 `QjMobileHandle` 共享的队列状态。
#[derive(Debug, Default)]
pub(crate) struct BridgePredictorState {
    pub(super) pending: Option<PredictionRequest>,
    pub(super) cancelled: bool,
    pub(super) inbox: VecDeque<Prediction>,
}

impl BridgePredictorState {
    pub(crate) fn take_outbound_json(&mut self) -> Option<String> {
        if let Some(request) = self.pending.take() {
            self.cancelled = false;
            let payload = BridgePredictionRequestJson::from(request);
            return serde_json::to_string(&payload).ok();
        }
        if self.cancelled {
            self.cancelled = false;
            return Some(r#"{"cancelled":true}"#.to_owned());
        }
        None
    }

    pub(crate) fn push_result(&mut self, prediction: Prediction) {
        if self.inbox.len() >= 8 {
            self.inbox.pop_front();
        }
        self.inbox.push_back(prediction);
    }
}
