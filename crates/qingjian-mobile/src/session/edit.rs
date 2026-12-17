//! 移动端编辑板动作（方向移动、选区开关、全选、复制、剪切、粘贴），供 Android / iOS 宿主壳执行。

/// 文本编辑板光标移动方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CursorDirection {
    /// 上移一行。
    Up,

    /// 下移一行。
    Down,

    /// 左移一格。
    Left,

    /// 右移一格。
    Right,

    /// 移到开头。
    Start,

    /// 移到结尾。
    End,
}

impl CursorDirection {
    /// 转成稳定的紧凑编码（供 C ABI 与 JNI 传输）。
    pub const fn as_raw(self) -> u8 {
        match self {
            Self::Up => 0,
            Self::Down => 1,
            Self::Left => 2,
            Self::Right => 3,
            Self::Start => 4,
            Self::End => 5,
        }
    }
}

/// 文本编辑板语义动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditAction {
    /// 移动光标（`selecting == true` 时带着选区扩展）。
    Move {
        /// 移动方向。
        direction: CursorDirection,

        /// 是否处于选择态。
        selecting: bool,
    },

    /// 全选输入框内容。
    SelectAll,

    /// 复制选区。
    Copy,

    /// 剪切选区。
    Cut,

    /// 粘贴系统剪贴板内容。
    Paste,
}
