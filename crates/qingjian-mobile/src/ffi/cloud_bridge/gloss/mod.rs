//! 云释义兜底桥接：引擎把要查的词排进队列，宿主取走请求体去发，响应原文交回后在这里解析，引擎下一次查询时拿到。

mod filler;
mod outbound;
mod state;

pub(crate) use filler::BridgeGlossFiller;
pub(crate) use state::BridgeGlossState;
