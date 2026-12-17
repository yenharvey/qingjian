//! 云联想桥接：引擎只留最新一条请求，宿主取走去请求，结果回填后引擎下一次轮询时拿到。

mod predictor;
mod request;
mod result;
mod state;
mod word;

pub(crate) use predictor::BridgePredictor;
pub(crate) use result::BridgePredictionResultInput;
pub(crate) use state::BridgePredictorState;
