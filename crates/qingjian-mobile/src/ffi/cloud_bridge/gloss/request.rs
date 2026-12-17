//! 发往 Swift 的单条释义兜底请求。

use serde::Serialize;

/// 发往 Swift 的单条释义兜底请求。
#[derive(Debug, Serialize)]
pub(crate) struct BridgeGlossRequestJson {
    pub language: &'static str,
    pub word: String,
}
