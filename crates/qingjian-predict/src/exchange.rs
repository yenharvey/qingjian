//! 不经本 crate 联网的一问一答：给自己收发 HTTP 的宿主（iOS 键盘扩展走系统网络栈）拼请求体、从响应里取结果。
//!
//! 提示词、回复形状、token 上限与解析和联网实现（`CloudPredictor`、`CloudGlossFiller`）是同一套。
//! 回复格式固定发 `json_object`，接口拒绝时不降级：降级要看报错重发，留给联网实现。

use qingjian_core::{FilledGloss, Language, PredictionRequest};
use serde_json::{Value, json};

use crate::connection::prompt as connection_prompt;
use crate::gloss::prompt as gloss_prompt;
use crate::prompt::{self, MAX_TOKENS, Reply, TEMPERATURE};
use crate::reply::{self, ReplyFormat, ReplySchema};

/// 云联想、问字与翻译的请求体（OpenAI 兼容 `/chat/completions`）。
pub fn prediction_body(model: &str, request: &PredictionRequest) -> Value {
    chat_body(
        model,
        prompt::system_prompt(request),
        &prompt::user_prompt(request),
        MAX_TOKENS,
        &prompt::reply_schema(request),
    )
}

/// 从响应原文解析云联想、问字或翻译的结果；响应里没有正文时返回 `None`。
pub fn prediction_reply(response: &str, request: &PredictionRequest) -> Option<Reply> {
    reply_content(response).map(|content| prompt::parse_reply(&content, request))
}

/// 释义兜底的请求体：一批同一学习语言的词。
pub fn gloss_body(model: &str, language: Language, words: &[String]) -> Value {
    chat_body(
        model,
        gloss_prompt::system_prompt(language),
        &gloss_prompt::user_prompt(words),
        gloss_prompt::MAX_TOKENS,
        &gloss_prompt::reply_schema(language),
    )
}

/// 从响应原文解析释义兜底结果，只收请求过的词；解析不了返回空。
pub fn gloss_reply(response: &str, language: Language, words: &[String]) -> Vec<FilledGloss> {
    reply_content(response)
        .map(|content| gloss_prompt::parse_reply(&content, language, words))
        .unwrap_or_default()
}

/// 测试连接的请求体：一条最小请求，回复越短越好。
pub fn connection_test_body(model: &str) -> Value {
    chat_body(
        model,
        connection_prompt::SYSTEM_PROMPT,
        connection_prompt::USER_PROMPT,
        connection_prompt::MAX_TOKENS,
        &connection_prompt::reply_schema(),
    )
}

/// 响应里第一条非空正文，剥掉 Markdown 代码块围栏；响应不是 JSON 或没有正文时返回 `None`。
pub fn reply_content(response: &str) -> Option<String> {
    let response: Value = serde_json::from_str(response).ok()?;
    response
        .get("choices")?
        .as_array()?
        .iter()
        .filter_map(|choice| choice.pointer("/message/content")?.as_str())
        .find(|content| !content.trim().is_empty())
        .map(|content| reply::unfenced(content).to_owned())
}

fn chat_body(
    model: &str,
    system: &str,
    user: &str,
    max_tokens: u32,
    schema: &ReplySchema,
) -> Value {
    let mut body = json!({
        "model": model.trim(),
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user },
        ],
        "max_tokens": max_tokens,
        "temperature": f64::from(TEMPERATURE),
    });
    quantize_temperature(&mut body);
    ReplyFormat::JsonObject.apply(&mut body, schema);
    body
}

/// 请求体里的温度修成两位小数。f32 一进 `serde_json::Value` 就按 f64 存，会带上精度尾巴
/// （0.3 → 0.300000011920929），智谱这类限制两位小数的接口直接 400（code 1210）。
/// 各家接口都不拒绝合法值的两位小数表示，统一修无副作用。
pub(crate) fn quantize_temperature(body: &mut Value) {
    let Some(fields) = body.as_object_mut() else {
        return;
    };
    let Some(t) = fields.get("temperature").and_then(Value::as_f64) else {
        return;
    };
    let rounded = (t * 100.0).round() / 100.0;
    fields.insert(
        "temperature".to_owned(),
        serde_json::Number::from_f64(rounded).into(),
    );
}

#[cfg(test)]
mod tests {
    use qingjian_core::PredictionKind;

    use super::*;

    fn request() -> PredictionRequest {
        PredictionRequest {
            sequence: 7,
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

    fn response(content: &str) -> String {
        json!({ "choices": [{ "message": { "role": "assistant", "content": content } }] })
            .to_string()
    }

    #[test]
    fn prediction_body_carries_the_shared_prompt_and_json_format() {
        let request = request();
        let body = prediction_body(" deepseek-chat ", &request);
        assert_eq!(body["model"], "deepseek-chat");
        assert_eq!(body["messages"][0]["content"], prompt::SYSTEM_PROMPT);
        assert_eq!(
            body["messages"][1]["content"],
            prompt::user_prompt(&request)
        );
        assert_eq!(body["max_tokens"], MAX_TOKENS);
        assert_eq!(body["temperature"].to_string(), "0.3");
        assert_eq!(body["response_format"], json!({ "type": "json_object" }));
    }

    #[test]
    fn prediction_reply_reads_fenced_content_and_drops_the_local_first() {
        let content = "```json\n{\"words\":[{\"text\":\"天气\",\"pinyin\":\"tian qi\"},{\"text\":\"天启\",\"pinyin\":\"tian qi\"}],\"sentence\":null}\n```";
        let reply = prediction_reply(&response(content), &request()).unwrap();
        let texts: Vec<_> = reply.words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, ["天启"]);
    }

    #[test]
    fn responses_without_content_give_nothing() {
        assert!(prediction_reply("not json", &request()).is_none());
        assert!(prediction_reply(&response("  "), &request()).is_none());
        assert!(gloss_reply(r#"{"choices":[]}"#, Language::English, &["青简".into()]).is_empty());
    }

    #[test]
    fn gloss_round_trip_keeps_only_requested_words() {
        let words = vec!["开发".to_owned()];
        let body = gloss_body("m", Language::English, &words);
        assert_eq!(body["messages"][1]["content"], r#"{"words":["开发"]}"#);
        let content = r#"{"items":[{"w":"开发","pos":"v.","senses":[{"t":"develop"}]},{"w":"别的","pos":"n.","senses":[{"t":"other"}]}]}"#;
        let filled = gloss_reply(&response(content), Language::English, &words);
        assert_eq!(filled.len(), 1);
        assert_eq!(filled[0].word, "开发");
    }
}
