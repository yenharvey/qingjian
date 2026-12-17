//! 无障碍节点导出：向 Android TalkBack（`ExploreByTouchHelper`）与 iOS VoiceOver（`UIAccessibilityElement`）
//! 提供当前帧全部可交互区域的标签、语义角色与像素边界，避免壳侧重复计算任何布局坐标。

use serde::Serialize;

/// 无障碍节点语义角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessibilityRole {
    /// 软键盘按键。
    Key,

    /// 候选词槽位。
    Candidate,

    /// 工具栏或面板操作按钮。
    Button,

    /// 九宫格 / 数字键盘左侧栏条目。
    SideItem,
}

/// 单个可访问交互节点的屏幕像素描述。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccessibilityNode {
    /// 稳定虚拟节点 id（供 TalkBack `virtualViewId` 使用）。
    pub id: u32,

    /// 朗读文案。
    pub label: String,

    /// 语义角色。
    pub role: AccessibilityRole,

    /// 左上角 x（像素）。
    pub x: f32,

    /// 左上角 y（像素）。
    pub y: f32,

    /// 宽度（像素）。
    pub width: f32,

    /// 高度（像素）。
    pub height: f32,

    /// 是否处于选中 / 激活态（如 Shift 锁定、繁体开启、当前分类）。
    pub active: bool,
}
