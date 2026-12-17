//! 云联想与云释义的桥接：取请求、交回结果。

use std::ffi::c_char;

use crate::ffi::c_str_opt;
use crate::ffi::guard::ffi_guard;
use crate::ffi::handle::QjMobileHandle;

/// 接入或断开云联想与云释义兜底桥接（由 iOS 原生 `URLSession` 执行 HTTP，Rust 零网络依赖）。
///
/// # Safety
/// `handle` 必须有效。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_set_cloud_bridge(
    handle: *mut QjMobileHandle,
    predict_enabled: u8,
    gloss_enabled: u8,
    slots: u8,
    want_sentence: u8,
) {
    ffi_guard("qj_mobile_set_cloud_bridge", || {
        use crate::ffi::cloud_bridge::{BridgeGlossFiller, BridgePredictor};
        use qingjian_core::{NoGlossFiller, NoPredictor, PredictionPolicy};

        let Some(handle) = (unsafe { handle.as_mut() }) else {
            return;
        };
        if predict_enabled != 0 {
            let slots_usize = usize::from(slots.clamp(1, 6));
            let policy = PredictionPolicy {
                automatic: true,
                before: 64,
                after: 32,
                slots: slots_usize,
                max_items: (slots_usize + 2).min(6),
                sentence: want_sentence != 0,
            };
            let (predictor, state) = BridgePredictor::new(policy);
            handle.cloud_predictor = Some(state);
            handle.keyboard.set_predictor(Box::new(predictor));
        } else {
            handle.cloud_predictor = None;
            handle.keyboard.set_predictor(Box::new(NoPredictor));
        }

        if gloss_enabled != 0 {
            let (filler, state) = BridgeGlossFiller::new();
            handle.cloud_gloss = Some(state);
            handle.keyboard.set_gloss_filler(Box::new(filler));
        } else {
            handle.cloud_gloss = None;
            handle.keyboard.set_gloss_filler(Box::new(NoGlossFiller));
        }
    })
}

/// 当前是否处于自动云联想活跃态（正在组句且已开启云联想）。
///
/// # Safety
/// `handle` 必须有效。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_prediction_active(handle: *const QjMobileHandle) -> u8 {
    ffi_guard("qj_mobile_prediction_active", || {
        let Some(handle) = (unsafe { handle.as_ref() }) else {
            return 0;
        };
        u8::from(handle.keyboard.prediction_active())
    })
}

/// 取出待发往网络层的云联想请求 JSON（或 `{"cancelled":true}`）；无待发请求返回 null。
///
/// # Safety
/// `handle` 必须有效；`out_len` 若非空必须可写。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_take_prediction_request_json(
    handle: *mut QjMobileHandle,
    out_len: *mut usize,
) -> *const u8 {
    ffi_guard("qj_mobile_take_prediction_request_json", || {
        let Some(handle) = (unsafe { handle.as_mut() }) else {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return std::ptr::null();
        };
        let Some(state) = &handle.cloud_predictor else {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return std::ptr::null();
        };
        let outbound = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take_outbound_json();
        let Some(json) = outbound else {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return std::ptr::null();
        };
        handle.last_query_text = json;
        if !out_len.is_null() {
            unsafe { *out_len = handle.last_query_text.len() };
        }
        handle.last_query_text.as_ptr()
    })
}

/// 注入网络层返回的云联想结果 JSON 并立刻合入候选条；候选条有变化返回非 0。
///
/// # Safety
/// `handle` 必须有效；`json` 若非空必须为合法 UTF-8 C 字符串。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_push_prediction_result_json(
    handle: *mut QjMobileHandle,
    json: *const c_char,
) -> u8 {
    ffi_guard("qj_mobile_push_prediction_result_json", || {
        use crate::ffi::cloud_bridge::BridgePredictionResultInput;

        let Some(handle) = (unsafe { handle.as_mut() }) else {
            return 0;
        };
        let Some(json) = (unsafe { c_str_opt(json) }) else {
            return 0;
        };
        let Some(state) = &handle.cloud_predictor else {
            return 0;
        };
        let Ok(input) = serde_json::from_str::<BridgePredictionResultInput>(json) else {
            return 0;
        };
        state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push_result(input.into_prediction());
        u8::from(handle.keyboard.poll_prediction())
    })
}

/// 批量取出待问云端的释义兜底请求 JSON 数组 `[{"language":"en","word":"..."}]`；空返回 null。
///
/// # Safety
/// `handle` 必须有效；`out_len` 若非空必须可写。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_take_gloss_requests_json(
    handle: *mut QjMobileHandle,
    max_batch: u32,
    out_len: *mut usize,
) -> *const u8 {
    ffi_guard("qj_mobile_take_gloss_requests_json", || {
        let Some(handle) = (unsafe { handle.as_mut() }) else {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return std::ptr::null();
        };
        let Some(state) = &handle.cloud_gloss else {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return std::ptr::null();
        };
        let batch = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take_batch_json(max_batch.clamp(1, 32) as usize);
        let Some(json) = batch else {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return std::ptr::null();
        };
        handle.last_query_text = json;
        if !out_len.is_null() {
            unsafe { *out_len = handle.last_query_text.len() };
        }
        handle.last_query_text.as_ptr()
    })
}

/// 注入云端释义兜底结果 JSON 数组并立刻写入个人释义表；返回已落盘条数。
///
/// # Safety
/// `handle` 必须有效；`json` 若非空必须为合法 UTF-8 C 字符串。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qj_mobile_push_gloss_results_json(
    handle: *mut QjMobileHandle,
    json: *const c_char,
) -> u32 {
    ffi_guard("qj_mobile_push_gloss_results_json", || {
        use crate::ffi::cloud_bridge::BridgeGlossResultInput;

        let Some(handle) = (unsafe { handle.as_mut() }) else {
            return 0;
        };
        let Some(json) = (unsafe { c_str_opt(json) }) else {
            return 0;
        };
        let Some(state) = &handle.cloud_gloss else {
            return 0;
        };
        let Ok(items) = serde_json::from_str::<Vec<BridgeGlossResultInput>>(json) else {
            return 0;
        };
        let filled: Vec<_> = items
            .into_iter()
            .filter_map(|item| item.into_filled())
            .collect();
        let count = filled.len() as u32;
        if count == 0 {
            return 0;
        }
        state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push_results(filled);
        let _ = handle.keyboard.poll_prediction();
        count
    })
}
