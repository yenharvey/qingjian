//! 零网络依赖的云联想 / 云释义桥接（供 iOS `.appex` 通过原生 `URLSession` 执行 HTTP 请求）。
//!
//! Rust 侧只维护极小的非阻塞队列，不引入 `tokio` / `reqwest` / `rustls`，守住 48 MB 内存预算。

mod gloss;
mod prediction;

pub(crate) use gloss::BridgeGlossFiller;
pub(crate) use gloss::BridgeGlossResultInput;
pub(crate) use gloss::BridgeGlossState;
pub(crate) use prediction::BridgePredictionResultInput;
pub(crate) use prediction::BridgePredictor;
pub(crate) use prediction::BridgePredictorState;

#[cfg(test)]
mod tests {
    use qingjian_core::{
        FilledGloss, GlossFiller, Language, PartOfSpeech, PredictionKind, PredictionPolicy,
        PredictionRequest, Predictor,
    };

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
