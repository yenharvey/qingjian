//! 云联想桥接：引擎只留最新一条请求，宿主取走请求体去发，响应原文交回后在这里解析，引擎下一次轮询时拿到。

mod outbound;
mod predictor;
mod state;

pub(crate) use predictor::BridgePredictor;
pub(crate) use state::BridgePredictorState;
