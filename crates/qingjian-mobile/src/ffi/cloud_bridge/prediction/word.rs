//! Swift 回传的一条云端词候选。

use serde::Deserialize;

/// Swift 回传的一条云端词候选。
#[derive(Debug, Deserialize)]
pub(crate) struct BridgeCloudWordInput {
    pub text: String,
    #[serde(default)]
    pub pinyin: String,
    #[serde(default)]
    pub reading: Option<String>,
}
