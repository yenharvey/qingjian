//! 挂入 `Engine` 的非阻塞云联想桥接实现。

use std::sync::{Arc, Mutex, PoisonError};

use qingjian_core::{Prediction, PredictionPolicy, PredictionRequest, Predictor};

use crate::ffi::cloud_bridge::prediction::state::BridgePredictorState;

/// 挂入 `Engine` 的非阻塞云联想桥接实现。
pub(crate) struct BridgePredictor {
    policy: PredictionPolicy,
    state: Arc<Mutex<BridgePredictorState>>,
}

impl BridgePredictor {
    /// `model` 写进请求体的模型名。
    pub(crate) fn new(
        policy: PredictionPolicy,
        model: String,
    ) -> (Self, Arc<Mutex<BridgePredictorState>>) {
        let state = Arc::new(Mutex::new(BridgePredictorState::new(model)));
        (
            Self {
                policy,
                state: Arc::clone(&state),
            },
            state,
        )
    }
}

impl Predictor for BridgePredictor {
    fn policy(&self) -> PredictionPolicy {
        self.policy
    }

    fn submit(&mut self, request: PredictionRequest) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.pending = Some(request);
        guard.cancelled = false;
    }

    fn cancel(&mut self) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.pending = None;
        guard.cancelled = true;
    }

    fn poll(&mut self) -> Option<Prediction> {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.inbox.pop_front()
    }
}
