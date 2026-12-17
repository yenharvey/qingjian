//! 待发往 Swift `URLSession` 的云联想请求快照。

use qingjian_core::{PredictionKind, PredictionRequest};
use serde::Serialize;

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
