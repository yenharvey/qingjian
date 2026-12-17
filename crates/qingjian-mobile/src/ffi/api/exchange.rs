//! 不经句柄的一问一答：快捷翻译与测试连接的请求体、从响应原文里取结果。
//!
//! 返回的字符串都由 Rust 分配，调用方用完交给 [`qj_mobile_string_free`]。

use std::ffi::{CString, c_char};

use qingjian_core::{PredictionKind, PredictionRequest};
use qingjian_predict::exchange;

use crate::ffi::c_str_opt;
use crate::ffi::guard::ffi_guard;

/// 快捷翻译请求体。原文去掉首尾空白后为空、或参数不是合法 UTF-8 时返回 null。
///
/// `source` 是语言对的另一端，与 `target` 相同或为空时不发；原文已是目标语言时模型改译成它。
///
/// # Safety
/// 各参数若非空必须为合法 UTF-8 C 字符串。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_translate_body(
    model: *const c_char,
    text: *const c_char,
    source: *const c_char,
    target: *const c_char,
) -> *mut c_char {
    ffi_guard("qj_mobile_translate_body", || {
        let (Some(model), Some(text)) = (unsafe { c_str_opt(model) }, unsafe { c_str_opt(text) })
        else {
            return std::ptr::null_mut();
        };
        let text = text.trim();
        if text.is_empty() {
            return std::ptr::null_mut();
        }
        let request = unsafe { translate_request(text, source, target) };
        into_c_string(exchange::prediction_body(model, &request).to_string())
    })
}

/// 从快捷翻译的响应原文里取译文；没有译文时返回 null。
///
/// # Safety
/// 各参数若非空必须为合法 UTF-8 C 字符串。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_translate_reply(
    response: *const c_char,
    source: *const c_char,
    target: *const c_char,
) -> *mut c_char {
    ffi_guard("qj_mobile_translate_reply", || {
        let Some(response) = (unsafe { c_str_opt(response) }) else {
            return std::ptr::null_mut();
        };
        let request = unsafe { translate_request("", source, target) };
        exchange::prediction_reply(response, &request)
            .and_then(|reply| reply.sentence)
            .map_or(std::ptr::null_mut(), into_c_string)
    })
}

/// 测试连接的请求体。
///
/// # Safety
/// `model` 若非空必须为合法 UTF-8 C 字符串。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_connection_test_body(model: *const c_char) -> *mut c_char {
    ffi_guard("qj_mobile_connection_test_body", || {
        let model = unsafe { c_str_opt(model) }.unwrap_or_default();
        into_c_string(exchange::connection_test_body(model).to_string())
    })
}

/// 响应原文里第一条非空正文；没有时返回 null。测试连接用它判断模型有没有回话。
///
/// # Safety
/// `response` 若非空必须为合法 UTF-8 C 字符串。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_reply_content(response: *const c_char) -> *mut c_char {
    ffi_guard("qj_mobile_reply_content", || {
        unsafe { c_str_opt(response) }
            .and_then(exchange::reply_content)
            .map_or(std::ptr::null_mut(), into_c_string)
    })
}

/// 释放本文件各函数返回的字符串；空指针忽略。
///
/// # Safety
/// `ptr` 必须是本文件函数返回、且尚未释放的指针。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_string_free(ptr: *mut c_char) {
    ffi_guard("qj_mobile_string_free", || {
        if !ptr.is_null() {
            drop(unsafe { CString::from_raw(ptr) });
        }
    })
}

/// 组一条翻译请求：解析回复只看种类与目标语言，请求体还要原文与语言对。
///
/// # Safety
/// `source`、`target` 若非空必须为合法 UTF-8 C 字符串。
unsafe fn translate_request(
    text: &str,
    source: *const c_char,
    target: *const c_char,
) -> PredictionRequest {
    let target = unsafe { c_str_opt(target) }.unwrap_or_default().trim();
    let source = unsafe { c_str_opt(source) }.unwrap_or_default().trim();
    PredictionRequest {
        sequence: 0,
        manual: true,
        kind: PredictionKind::Translate,
        before: String::new(),
        after: String::new(),
        pinyin: String::new(),
        letters: String::new(),
        syllables: 0,
        candidates: Vec::new(),
        guess: String::new(),
        max_items: 0,
        want_sentence: false,
        text: text.to_owned(),
        source_language: if source == target { "" } else { source }.to_owned(),
        target_language: target.to_owned(),
    }
}

/// 交给 C 的字符串；正文里有 NUL（不该出现）时返回 null。
fn into_c_string(text: String) -> *mut c_char {
    CString::new(text).map_or(std::ptr::null_mut(), CString::into_raw)
}
