//! Swift 回传的一条词释义结果。

use std::str::FromStr;

use qingjian_core::{FilledGloss, Language, PartOfSpeech, Sense, Translation};
use serde::Deserialize;

use crate::ffi::cloud_bridge::gloss::sense::BridgeGlossSenseInput;

/// Swift 回传的一条词释义结果。
#[derive(Debug, Deserialize)]
pub(crate) struct BridgeGlossResultInput {
    pub language: String,
    pub word: String,
    #[serde(default)]
    pub senses: Vec<BridgeGlossSenseInput>,
}

impl BridgeGlossResultInput {
    pub(crate) fn into_filled(self) -> Option<FilledGloss> {
        let language = Language::from_str(&self.language).ok()?;
        let word = self.word.trim().to_owned();
        if word.is_empty() {
            return None;
        }
        let senses: Vec<Sense> = self
            .senses
            .into_iter()
            .filter_map(|item| {
                let text = item.text.trim().to_owned();
                if text.is_empty() {
                    return None;
                }
                let part_of_speech = item
                    .pos
                    .as_deref()
                    .and_then(|raw| PartOfSpeech::from_str(raw).ok());
                let reading = item
                    .reading
                    .map(|r| r.trim().to_owned())
                    .filter(|r| !r.is_empty());
                Some(Sense {
                    part_of_speech,
                    text,
                    reading,
                    pronunciation: None,
                    fresh: false,
                })
            })
            .collect();
        if senses.is_empty() {
            return None;
        }
        Some(FilledGloss {
            word,
            translation: Translation::new(language, senses),
        })
    }
}
