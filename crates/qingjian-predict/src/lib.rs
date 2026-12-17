//! 云联想：[`qingjian_core::Predictor`] 的网络实现，接 OpenAI 兼容的聊天接口（首个目标是 DeepSeek）。
//!
//! 请求在独立线程里发，主线程只往通道里丢请求、从通道里取结果，永远不阻塞输入。
//! 「最新请求优先」：防抖窗口内只发最后一个请求；结果带序号，Core 丢弃过期的。
//!
//! [`exchange`] 只拼请求体、解析回复，不联网，给自己收发 HTTP 的宿主用；关掉 `network` 特性时只剩这部分。
//!
//! [`CloudGlossFiller`] 是释义兜底（[`qingjian_core::GlossFiller`]）的网络实现，独立线程，攒批问、不丢请求。

#![forbid(unsafe_code)]

// 两个 TLS 特性同时开时（工作区一起编：桌面缺省 native-tls，安卓开 rustls）用的是系统 TLS，
// 根证书表这时编不进去，这里引一下免得 Cargo 报它没用
#[cfg(feature = "rustls")]
use webpki_roots as _;

#[cfg(feature = "network")]
mod cache;
#[cfg(feature = "network")]
mod chat_client;
#[cfg(feature = "network")]
mod cloud_predictor;
mod config;
mod connection;
#[cfg(feature = "network")]
mod error;
pub mod exchange;
mod gloss;
mod prompt;
mod reply;
#[cfg(feature = "network")]
mod suspension;
#[cfg(feature = "network")]
mod usage;
#[cfg(feature = "network")]
mod worker;

#[cfg(feature = "network")]
pub use cloud_predictor::CloudPredictor;
pub use config::PredictConfig;
#[cfg(feature = "network")]
pub use connection::{ConnectionReport, ConnectionTest};
#[cfg(feature = "network")]
pub use error::PredictError;
#[cfg(feature = "network")]
pub use gloss::CloudGlossFiller;
pub use prompt::Reply;

#[cfg(feature = "network")]
pub use usage::{
    API_USAGE_FILE, API_USAGE_HOURLY_FILE, ApiUsageHour, ApiUsageHours, ApiUsageStats,
};
