//! 交给宿主去发的一条云联想请求。

use serde::Serialize;

/// 交给宿主去发的一条云联想请求：序号与是否手动触发决定防抖，`body` 原样作 HTTP 请求体。
#[derive(Debug, Serialize)]
pub(crate) struct BridgePredictionOutbound {
    pub seq: u64,
    pub manual: bool,
    pub body: String,
}
