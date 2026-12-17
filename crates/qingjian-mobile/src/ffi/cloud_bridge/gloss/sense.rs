//! Swift 回传的释义里的一条义项。

use serde::Deserialize;

/// 释义结果里的一条义项：译词、可选词性与读音。
#[derive(Debug, Deserialize)]
pub(crate) struct BridgeGlossSenseInput {
    pub text: String,
    #[serde(default)]
    pub pos: Option<String>,
    #[serde(default)]
    pub reading: Option<String>,
}
