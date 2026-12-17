//! Swift 回传的云联想结果。

use qingjian_core::{CloudWord, Prediction};
use serde::Deserialize;

use crate::ffi::cloud_bridge::prediction::word::BridgeCloudWordInput;

/// Swift 回传的云联想结果。
#[derive(Debug, Deserialize)]
pub(crate) struct BridgePredictionResultInput {
    pub seq: u64,
    #[serde(default)]
    pub words: Vec<BridgeCloudWordInput>,
    #[serde(default)]
    pub sentence: Option<String>,
}

impl BridgePredictionResultInput {
    pub(crate) fn into_prediction(self) -> Prediction {
        let words = self
            .words
            .into_iter()
            .filter(|word| !word.text.trim().is_empty())
            .map(|word| {
                let syllables = word
                    .pinyin
                    .split_whitespace()
                    .filter(|seg| !seg.is_empty())
                    .map(|seg| seg.to_ascii_lowercase())
                    .collect();
                CloudWord {
                    text: word.text.trim().to_owned(),
                    syllables,
                    reading: word
                        .reading
                        .map(|r| r.trim().to_owned())
                        .filter(|r| !r.is_empty()),
                }
            })
            .collect();
        let sentence = self
            .sentence
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        Prediction {
            sequence: self.seq,
            words,
            sentence,
        }
    }
}
