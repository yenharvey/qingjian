//! C ABI 透明值类型（全部 `#[repr(C)]`，高频触摸与渲染路径零 JSON 序列化）。

use bamboo_slip::{DirtyRect, TouchPhase};

use crate::layout::SurfaceMetrics;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QjTouchPhase {
    /// 手指按下。
    Down = 0,

    /// 手指移动。
    Move = 1,

    /// 手指抬起。
    Up = 2,

    /// 系统中断取消。
    Cancel = 3,
}

impl QjTouchPhase {
    /// 安全解析外部 C 传入的原始字节，非法值返回 `None`（防止跨 FFI 枚举 UB）。
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Down),
            1 => Some(Self::Move),
            2 => Some(Self::Up),
            3 => Some(Self::Cancel),
            _ => None,
        }
    }
}

impl From<QjTouchPhase> for TouchPhase {
    fn from(value: QjTouchPhase) -> Self {
        match value {
            QjTouchPhase::Down => Self::Down,
            QjTouchPhase::Move => Self::Move,
            QjTouchPhase::Up => Self::Up,
            QjTouchPhase::Cancel => Self::Cancel,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QjCommandKind {
    /// 队列已空。
    None = 0,

    /// 向输入框提交 UTF-8 文本（读 `text_ptr` / `text_len`）。
    CommitText = 1,

    /// 向输入框光标前删除 `delete_count` 个字符。
    DeleteBackward = 2,

    /// 向输入框插入换行。
    InsertNewline = 3,

    /// 切换下一个系统输入法（地球键）。
    AdvanceInputMode = 4,

    /// 按字符数移动光标（读 `cursor_delta`）。
    MoveCursor = 5,

    /// 删除键上滑清空光标前文字。
    ClearBeforeCursor = 6,

    /// 收起软键盘。
    HideKeyboard = 7,

    /// 文本编辑板动作（读 `edit_op` 与 `edit_selecting`）。
    EditAction = 8,

    /// 打开宿主设置页。
    OpenSettings = 9,

    /// 启动语音输入。
    OpenVoice = 10,

    /// 打开快捷翻译条。
    OpenTranslate = 11,

    /// 打开剪贴板或常用语面板（`edit_selecting != 0` 表示定位到常用语）。
    OpenClipboard = 12,

    /// 把功能面板/定制工具栏就地修改的设置同步回宿主（`text_ptr`/`text_len` 为 `key=value`）。
    SetSetting = 13,

    /// 键盘高度百分比调整（`delete_count` 为目标百分比，`edit_selecting != 0` 表示需要持久化）。
    SetHeightPercent = 14,

    /// 把指定 UTF-8 文本写入系统剪贴板（读 `text_ptr` / `text_len`）。
    CopyToClipboard = 15,

    /// 本地剪贴板历史发生删除/清空变更，通知宿主同步。
    ClipboardChanged = 16,

    /// 长按空格请求宿主启动按住说话识别。
    VoiceHoldStart = 17,

    /// 语音面板撤回取消本次录音。
    VoiceCancel = 18,

    /// 语音面板结束录音（`edit_op != 0` 执行回车动作，`edit_selecting != 0` 收起键盘）。
    VoiceFinish = 19,

    /// 打开浮层常用语编辑器（`text_ptr`/`text_len` 为分组名，`delete_count` 为索引+1，0 表示新增）。
    EditPhrase = 20,

    /// 打开浮层剪贴板条目编辑器（`delete_count` 为索引，`text_ptr`/`text_len` 为原文）。
    EditClip = 21,

    /// 提交剪贴板图片（`text_ptr`/`text_len` 为图片路径）。
    CommitImage = 22,

    /// 保存剪贴板图片到相册（`text_ptr`/`text_len` 为图片路径）。
    SaveImage = 23,

    /// 成对符号自动补全（`text_ptr`/`text_len` 为成对文本，`delete_count` 为退格数）。
    CommitPair = 24,

    /// 成对符号跳过右半边（`text_ptr`/`text_len` 为右半边字符）。
    SkipCloser = 25,

    /// 成对符号成对退格（`text_ptr`/`text_len` 为两字符拼接 `open+close`）。
    DeletePair = 26,

    /// 长按剪贴板图片卡片，请求宿主展示全屏预览（`text_ptr`/`text_len` 为图片路径）。
    PreviewImage = 27,

    /// 在候选条/提示栏展示一条短暂提示文案（如删词结果）。
    ShowNotice = 28,

    /// 非组句态按下删除键前通知宿主快照光标前文字，供上滑清空完整撤销。
    PrepareBackspace = 29,

    /// 切换当前应用的游戏键盘开关。
    ToggleGameKeyboard = 30,

    /// 删除键下滑删除光标前的整行（宿主读取光标前正文调用 `qj_mobile_apply_delete_line`）。
    DeleteLine = 31,

    /// 删除键快速左划删除光标前的一个词（宿主读取光标前正文调用 `qj_mobile_apply_delete_word`）。
    DeleteWord = 32,

    /// 删除键左拖在非组句态连续删 `delete_count` 格（宿主循环调用 `qj_mobile_apply_delete_drag_step`）。
    DeleteDragStep = 33,

    /// 删除键左拖在非组句态松手结算（宿主读取光标前正文调用 `qj_mobile_finish_delete_drag`）。
    EndDeleteDrag = 34,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct QjMetrics {
    /// 容器逻辑宽度（点）。
    pub width_pt: f32,

    /// 容器逻辑高度（点）。
    pub height_pt: f32,

    /// 屏幕缩放倍数。
    pub scale: f32,

    /// 底部安全区留白（点）。
    pub safe_bottom_pt: f32,

    /// 非 0 表示必须显示地球键。
    pub needs_globe_key: u8,

    /// 非 0 表示中文态使用全角标点。
    pub full_width_punct: u8,

    /// 键盘高度百分比（0 视为 100）。
    pub height_percent: u16,
}

impl From<QjMetrics> for SurfaceMetrics {
    fn from(value: QjMetrics) -> Self {
        Self {
            width_pt: value.width_pt,
            height_pt: value.height_pt,
            scale: value.scale,
            safe_bottom_pt: value.safe_bottom_pt,
            needs_globe_key: value.needs_globe_key != 0,
            chinese_mode: true,
            full_width_punct: value.full_width_punct != 0,
            height_percent: if value.height_percent == 0 {
                100
            } else {
                value.height_percent
            },
        }
    }
}

/// `QjTouchResult::haptic` 位标志：无触觉反馈。
pub const QJ_HAPTIC_NONE: u8 = 0;

/// `QjTouchResult::haptic` 位标志：轻敲按键反馈（bit 0）。
pub const QJ_HAPTIC_TAP: u8 = 1 << 0;

/// `QjTouchResult::haptic` 位标志：长按弹窗 / 空格进光标 / 连选触发反馈（bit 1）。
pub const QJ_HAPTIC_HOLD: u8 = 1 << 1;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct QjTouchResult {
    /// 触觉反馈位标志（`0` 无，`QJ_HAPTIC_TAP` 轻敲，`QJ_HAPTIC_HOLD` 长按/弹窗；非 0 兼容旧判断）。
    pub haptic: u8,

    /// 非 0 表示画面有更新，应调用 `qj_mobile_render`。
    pub needs_render: u8,

    /// 本次新增后队列里待消费的命令总数。
    pub command_count: u32,

    /// 下次调用 `qj_mobile_tick` 的等待毫秒数；0 表示无需定时唤醒。
    pub next_tick_ms: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct QjCommand {
    /// 命令类型。
    pub kind: QjCommandKind,

    /// 仅 `DeleteBackward` 有效。
    pub delete_count: u32,

    /// 仅 `MoveCursor` 有效（负向左，正向右）。
    pub cursor_delta: i32,

    /// 仅 `EditAction` 有效：`0..=5` 方向移动（上/下/左/右/首/尾），`6` 全选、`7` 复制、`8` 剪切、`9` 粘贴。
    pub edit_op: u8,

    /// 仅 `EditAction` 移动类有效：非 0 表示带着选区移动。
    pub edit_selecting: u8,

    /// 仅 `CommitText` 有效：指向 UTF-8 字节缓冲（非 NUL 结尾，有效期至下次 `qj_mobile_next_command` 或销毁句柄）。
    pub text_ptr: *const u8,

    /// 仅 `CommitText` 有效：UTF-8 字节长度。
    pub text_len: usize,
}

impl Default for QjCommand {
    fn default() -> Self {
        Self {
            kind: QjCommandKind::None,
            delete_count: 0,
            cursor_delta: 0,
            edit_op: 0,
            edit_selecting: 0,
            text_ptr: std::ptr::null(),
            text_len: 0,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QjDirtyRect {
    /// 左上角 x（像素）。
    pub x: u32,

    /// 左上角 y（像素）。
    pub y: u32,

    /// 宽度（像素）；为 0 表示空矩形。
    pub width: u32,

    /// 高度（像素）；为 0 表示空矩形。
    pub height: u32,
}

impl From<DirtyRect> for QjDirtyRect {
    fn from(value: DirtyRect) -> Self {
        Self {
            x: value.x,
            y: value.y,
            width: value.width,
            height: value.height,
        }
    }
}

impl From<QjDirtyRect> for DirtyRect {
    fn from(value: QjDirtyRect) -> Self {
        Self {
            x: value.x,
            y: value.y,
            width: value.width,
            height: value.height,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct QjFrameView {
    /// 指向预乘 RGBA8 帧缓冲首地址（零拷贝只读视图，有效期至下一次修改/渲染/销毁句柄）。
    pub pixels: *const u8,

    /// 缓冲总字节数。
    pub byte_len: usize,

    /// 像素宽度。
    pub width: u32,

    /// 像素高度。
    pub height: u32,

    /// 行跨度字节数（`width * 4`）。
    pub stride_bytes: usize,
}

impl Default for QjFrameView {
    fn default() -> Self {
        Self {
            pixels: std::ptr::null(),
            byte_len: 0,
            width: 0,
            height: 0,
            stride_bytes: 0,
        }
    }
}
