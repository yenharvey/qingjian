//! 交给宿主去发的一批释义兜底请求。

use serde::Serialize;

/// 交给宿主去发的一批释义兜底请求：响应原文按 `id` 交回，`body` 原样作 HTTP 请求体。
#[derive(Debug, Serialize)]
pub(crate) struct BridgeGlossOutbound {
    pub id: u64,
    pub body: String,
}
