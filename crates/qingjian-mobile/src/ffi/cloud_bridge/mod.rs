//! 云联想 / 云释义桥接：Rust 拼好请求体、解析响应原文，宿主（iOS 键盘扩展）只用系统 `URLSession` 收发。
//!
//! 提示词与解析来自 `qingjian-predict` 的不联网部分，不引入 `tokio` / `reqwest` / `rustls`，守住 48 MB 内存预算。

mod gloss;
mod prediction;

pub(crate) use gloss::BridgeGlossFiller;
pub(crate) use gloss::BridgeGlossState;
pub(crate) use prediction::BridgePredictor;
pub(crate) use prediction::BridgePredictorState;

#[cfg(test)]
mod tests {
    use qingjian_core::{
        GlossFiller, Language, PartOfSpeech, PredictionKind, PredictionPolicy, PredictionRequest,
        Predictor,
    };
    use serde_json::{Value, json};

    use super::*;

    fn response(content: Value) -> String {
        json!({ "choices": [{ "message": { "role": "assistant", "content": content.to_string() } }] })
            .to_string()
    }

    fn compose(seq: u64) -> PredictionRequest {
        PredictionRequest {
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
        }
    }

    #[test]
    fn predictor_bridge_latest_wins_and_cancel() {
        let (mut predictor, state) = BridgePredictor::new(PredictionPolicy::default(), "m".into());
        predictor.submit(compose(1));
        predictor.submit(compose(2));
        let json = state.lock().unwrap().take_outbound_json().unwrap();
        let outbound: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(outbound["seq"], 2);
        let body: Value = serde_json::from_str(outbound["body"].as_str().unwrap()).unwrap();
        assert_eq!(body["model"], "m");
        assert!(state.lock().unwrap().take_outbound_json().is_none());

        predictor.cancel();
        let cancel_json = state.lock().unwrap().take_outbound_json().unwrap();
        assert_eq!(cancel_json, r#"{"cancelled":true}"#);
    }

    #[test]
    fn prediction_responses_are_parsed_for_the_request_in_flight_only() {
        let (mut predictor, state) = BridgePredictor::new(PredictionPolicy::default(), "m".into());
        predictor.submit(compose(3));
        state.lock().unwrap().take_outbound_json().unwrap();
        let reply = response(json!({
            "words": [{ "text": "天启", "pinyin": "tian qi" }],
            "sentence": null,
        }));
        assert!(!state.lock().unwrap().push_response(2, &reply));
        assert!(state.lock().unwrap().push_response(3, &reply));
        let prediction = predictor.poll().unwrap();
        assert_eq!(prediction.sequence, 3);
        assert_eq!(prediction.words[0].text, "天启");
        assert_eq!(prediction.words[0].syllables, ["tian", "qi"]);
        assert!(!state.lock().unwrap().push_response(3, &reply));
    }

    #[test]
    fn gloss_bridge_batches_one_language_and_parses_responses() {
        let (mut filler, state) = BridgeGlossFiller::new("m".into());
        filler.request(Language::English, "青简");
        filler.request(Language::English, "青简");
        filler.request(Language::Japanese, "开发");
        filler.request(Language::English, "开发");

        let json = state.lock().unwrap().take_request_json(8).unwrap();
        let outbound: Value = serde_json::from_str(&json).unwrap();
        let id = outbound["id"].as_u64().unwrap();
        let body: Value = serde_json::from_str(outbound["body"].as_str().unwrap()).unwrap();
        assert_eq!(
            body["messages"][1]["content"],
            r#"{"words":["青简","开发"]}"#
        );

        let reply = response(json!({ "items": [
            { "w": "青简", "pos": "n.", "senses": [{ "t": "bamboo slip" }] },
        ] }));
        assert_eq!(state.lock().unwrap().push_response(id + 1, &reply), 0);
        assert_eq!(state.lock().unwrap().push_response(id, &reply), 1);
        let out = filler.poll();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].word, "青简");
        assert_eq!(out[0].translation.senses()[0].text, "bamboo slip");
        assert_eq!(
            out[0].translation.senses()[0].part_of_speech,
            Some(PartOfSpeech::Noun)
        );

        let json = state.lock().unwrap().take_request_json(8).unwrap();
        let outbound: Value = serde_json::from_str(&json).unwrap();
        let body: Value = serde_json::from_str(outbound["body"].as_str().unwrap()).unwrap();
        assert_eq!(body["messages"][1]["content"], r#"{"words":["开发"]}"#);
        assert!(state.lock().unwrap().take_request_json(8).is_none());
    }
}
