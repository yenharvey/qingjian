//! 零网络依赖的云联想 / 云释义桥接（供 iOS `.appex` 通过原生 `URLSession` 执行 HTTP 请求）。
//!
//! Rust 侧只维护极小的非阻塞队列，不引入 `tokio` / `reqwest` / `rustls`，守住 48 MB 内存预算。

use std::collections::{HashSet, VecDeque};
use std::str::FromStr;
use std::sync::{Arc, Mutex, PoisonError};

use qingjian_core::{
    CloudWord, FilledGloss, GlossFiller, Language, PartOfSpeech, Prediction, PredictionKind,
    PredictionPolicy, PredictionRequest, Predictor, Sense, Translation,
};
use serde::{Deserialize, Serialize};

/// 释义去重缓存上限，避免长会话无限增长。
const MAX_SEEN_GLOSSES: usize = 2048;

/// 待发往 Swift `URLSession` 的云联想请求快照。
#[derive(Debug, Serialize)]
pub(crate) struct BridgePredictionRequestJson {
    pub seq: u64,
    pub manual: bool,
    pub kind: &'static str,
    pub letters: String,
    pub pinyin: String,
    pub syllables: usize,
    pub before: String,
    pub after: String,
    pub local_sentence: String,
    pub local_candidates: Vec<String>,
    pub max_items: usize,
    pub want_sentence: bool,
}

impl From<PredictionRequest> for BridgePredictionRequestJson {
    fn from(req: PredictionRequest) -> Self {
        let kind = match req.kind {
            PredictionKind::Compose => "compose",
            PredictionKind::Question => "question",
            PredictionKind::Translate => "translate",
            PredictionKind::CandidateTranslation => "candidate_translation",
        };
        Self {
            seq: req.sequence,
            manual: req.manual,
            kind,
            letters: req.letters,
            pinyin: req.pinyin,
            syllables: req.syllables,
            before: req.before,
            after: req.after,
            local_sentence: req.guess,
            local_candidates: req.candidates,
            max_items: req.max_items,
            want_sentence: req.want_sentence,
        }
    }
}

/// Swift 回传的一条云端词候选。
#[derive(Debug, Deserialize)]
pub(crate) struct BridgeCloudWordInput {
    pub text: String,
    #[serde(default)]
    pub pinyin: String,
    #[serde(default)]
    pub reading: Option<String>,
}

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

/// `BridgePredictor` 与 `QjMobileHandle` 共享的队列状态。
#[derive(Debug, Default)]
pub(crate) struct BridgePredictorState {
    pending: Option<PredictionRequest>,
    cancelled: bool,
    inbox: VecDeque<Prediction>,
}

impl BridgePredictorState {
    pub(crate) fn take_outbound_json(&mut self) -> Option<String> {
        if let Some(request) = self.pending.take() {
            self.cancelled = false;
            let payload = BridgePredictionRequestJson::from(request);
            return serde_json::to_string(&payload).ok();
        }
        if self.cancelled {
            self.cancelled = false;
            return Some(r#"{"cancelled":true}"#.to_owned());
        }
        None
    }

    pub(crate) fn push_result(&mut self, prediction: Prediction) {
        if self.inbox.len() >= 8 {
            self.inbox.pop_front();
        }
        self.inbox.push_back(prediction);
    }
}

/// 挂入 `Engine` 的非阻塞云联想桥接实现。
pub(crate) struct BridgePredictor {
    policy: PredictionPolicy,
    state: Arc<Mutex<BridgePredictorState>>,
}

impl BridgePredictor {
    pub(crate) fn new(policy: PredictionPolicy) -> (Self, Arc<Mutex<BridgePredictorState>>) {
        let state = Arc::new(Mutex::new(BridgePredictorState::default()));
        (
            Self {
                policy,
                state: Arc::clone(&state),
            },
            state,
        )
    }
}

impl Predictor for BridgePredictor {
    fn policy(&self) -> PredictionPolicy {
        self.policy
    }

    fn submit(&mut self, request: PredictionRequest) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.pending = Some(request);
        guard.cancelled = false;
    }

    fn cancel(&mut self) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.pending = None;
        guard.cancelled = true;
    }

    fn poll(&mut self) -> Option<Prediction> {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.inbox.pop_front()
    }
}

/// 发往 Swift 的单条释义兜底请求。
#[derive(Debug, Serialize)]
pub(crate) struct BridgeGlossRequestJson {
    pub language: &'static str,
    pub word: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct BridgeGlossSenseInput {
    pub text: String,
    #[serde(default)]
    pub pos: Option<String>,
    #[serde(default)]
    pub reading: Option<String>,
}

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

/// `BridgeGlossFiller` 与 `QjMobileHandle` 共享的释义兜底队列。
#[derive(Debug, Default)]
pub(crate) struct BridgeGlossState {
    pending: VecDeque<(Language, String)>,
    seen: HashSet<(Language, String)>,
    inbox: Vec<FilledGloss>,
}

impl BridgeGlossState {
    pub(crate) fn take_batch_json(&mut self, max_batch: usize) -> Option<String> {
        if self.pending.is_empty() || max_batch == 0 {
            return None;
        }
        let count = self.pending.len().min(max_batch);
        let mut batch = Vec::with_capacity(count);
        for _ in 0..count {
            if let Some((language, word)) = self.pending.pop_front() {
                batch.push(BridgeGlossRequestJson {
                    language: language.code(),
                    word,
                });
            }
        }
        serde_json::to_string(&batch).ok()
    }

    pub(crate) fn push_results(&mut self, results: Vec<FilledGloss>) {
        self.inbox.extend(results);
    }
}

/// 挂入 `Engine` 的非阻塞释义兜底桥接实现。
pub(crate) struct BridgeGlossFiller {
    state: Arc<Mutex<BridgeGlossState>>,
}

impl BridgeGlossFiller {
    pub(crate) fn new() -> (Self, Arc<Mutex<BridgeGlossState>>) {
        let state = Arc::new(Mutex::new(BridgeGlossState::default()));
        (
            Self {
                state: Arc::clone(&state),
            },
            state,
        )
    }
}

impl GlossFiller for BridgeGlossFiller {
    fn request(&mut self, language: Language, word: &str) {
        let trimmed = word.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (language, trimmed.to_owned());
        if guard.seen.contains(&key) {
            return;
        }
        if guard.seen.len() >= MAX_SEEN_GLOSSES {
            guard.seen.clear();
        }
        guard.seen.insert(key.clone());
        if guard.pending.len() >= 128 {
            guard.pending.pop_front();
        }
        guard.pending.push_back(key);
    }

    fn poll(&mut self) -> Vec<FilledGloss> {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut guard.inbox)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predictor_bridge_latest_wins_and_cancel() {
        let (mut predictor, state) = BridgePredictor::new(PredictionPolicy::default());
        let make_req = |seq| PredictionRequest {
            sequence: seq,
            manual: false,
            kind: PredictionKind::Compose,
            before: "今天".into(),
            after: String::new(),
            pinyin: "tian'qi".into(),
            letters: "tianqi".into(),
            syllables: 2,
            candidates: vec!["天气".into()],
            guess: "天气".into(),
            max_items: 4,
            want_sentence: true,
            text: String::new(),
            source_language: String::new(),
            target_language: String::new(),
        };
        predictor.submit(make_req(1));
        predictor.submit(make_req(2));
        let json = state.lock().unwrap().take_outbound_json().unwrap();
        assert!(json.contains("\"seq\":2"));
        assert!(state.lock().unwrap().take_outbound_json().is_none());

        predictor.cancel();
        let cancel_json = state.lock().unwrap().take_outbound_json().unwrap();
        assert_eq!(cancel_json, r#"{"cancelled":true}"#);
    }

    #[test]
    fn gloss_bridge_dedupes_and_parses_results() {
        let (mut filler, state) = BridgeGlossFiller::new();
        filler.request(Language::English, "青简");
        filler.request(Language::English, "青简");
        let batch = state.lock().unwrap().take_batch_json(8).unwrap();
        assert_eq!(batch, r#"[{"language":"en","word":"青简"}]"#);

        let parsed: Vec<BridgeGlossResultInput> = serde_json::from_str(
            r#"[{"language":"en","word":"青简","senses":[{"text":"bamboo slip","pos":"n."}]}]"#,
        )
        .unwrap();
        let filled: Vec<FilledGloss> = parsed.into_iter().filter_map(|x| x.into_filled()).collect();
        state.lock().unwrap().push_results(filled);
        let out = filler.poll();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].word, "青简");
        assert_eq!(out[0].translation.senses()[0].text, "bamboo slip");
        assert_eq!(
            out[0].translation.senses()[0].part_of_speech,
            Some(PartOfSpeech::Noun)
        );
    }
}
