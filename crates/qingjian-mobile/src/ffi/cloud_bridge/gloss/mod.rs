//! 云释义兜底桥接：引擎把要查的词排进队列，宿主取走去请求，结果回填后引擎下一次查询时拿到。

mod filler;
mod request;
mod result;
mod sense;
mod state;

pub(crate) use filler::BridgeGlossFiller;
pub(crate) use result::BridgeGlossResultInput;
pub(crate) use state::BridgeGlossState;
