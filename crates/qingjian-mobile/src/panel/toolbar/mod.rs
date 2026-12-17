//! 候选条非组句态可定制工具栏、高度调节手柄与组句态右端展开按钮的共享几何定义。

pub(in crate::panel) mod badge;
pub(in crate::panel) mod editor;

use crate::layout::KeyboardLayout;
use crate::surface::icons::PanelIcon;

/// 组句态候选条右端展开按钮逻辑宽度（点）。
pub const EXPAND_BUTTON_PT: f32 = 46.0;

/// 工具栏左右固定区宽度（点）。
pub const TOOLBAR_EDGE_PT: f32 = 62.0;

/// 工具栏中间区一屏最多同时展示的槽位数（与安卓 `Toolbar.VISIBLE_SLOTS = 5` 同值）。
pub const TOOLBAR_VISIBLE_SLOTS: usize = 5;

/// 工具栏中间可放的定制工具项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolbarTool {
    Emoji,
    Keyboards,
    Voice,
    Symbols,
    Clipboard,
    Translate,
    Resize,
    Phrases,
    SwitchInputMethod,
    Settings,
    Edit,
}

impl ToolbarTool {
    /// 全部可选工具（按 Android `ToolbarTool.entries` 固定顺序）。
    pub const ALL: [Self; 11] = [
        Self::Emoji,
        Self::Keyboards,
        Self::Voice,
        Self::Symbols,
        Self::Clipboard,
        Self::Translate,
        Self::Resize,
        Self::Phrases,
        Self::SwitchInputMethod,
        Self::Settings,
        Self::Edit,
    ];

    /// 缺省工具栏配置，也是「恢复默认」回到的顺序（与安卓 `ToolbarTool.DEFAULT` 同值）。
    pub const DEFAULT: [Self; 8] = [
        Self::Emoji,
        Self::Keyboards,
        Self::Voice,
        Self::Symbols,
        Self::Clipboard,
        Self::Translate,
        Self::Resize,
        Self::Edit,
    ];

    /// 持久化键名（与 Android `ToolbarTool.name` 一致）。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Emoji => "EMOJI",
            Self::Keyboards => "KEYBOARDS",
            Self::Voice => "VOICE",
            Self::Symbols => "SYMBOLS",
            Self::Clipboard => "CLIPBOARD",
            Self::Translate => "TRANSLATE",
            Self::Resize => "RESIZE",
            Self::Phrases => "PHRASES",
            Self::SwitchInputMethod => "SWITCH_INPUT_METHOD",
            Self::Settings => "SETTINGS",
            Self::Edit => "EDIT",
        }
    }

    /// 紧凑展示文案（工具栏胶囊内显示）。
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Emoji => "表情",
            Self::Keyboards => "键盘",
            Self::Voice => "语音",
            Self::Symbols => "符号",
            Self::Clipboard => "剪贴",
            Self::Translate => "翻译",
            Self::Resize => "高度",
            Self::Phrases => "常用",
            Self::SwitchInputMethod => "切法",
            Self::Settings => "设置",
            Self::Edit => "编辑",
        }
    }

    /// 对应的 24×24 矢量图标。
    pub const fn icon(self) -> PanelIcon {
        match self {
            Self::Emoji => PanelIcon::Emoji,
            Self::Keyboards => PanelIcon::Keyboard,
            Self::Voice => PanelIcon::Mic,
            Self::Symbols => PanelIcon::Symbols,
            Self::Clipboard => PanelIcon::Clipboard,
            Self::Translate => PanelIcon::Translate,
            Self::Resize => PanelIcon::Resize,
            Self::Phrases => PanelIcon::Phrases,
            Self::SwitchInputMethod => PanelIcon::Globe,
            Self::Settings => PanelIcon::Settings,
            Self::Edit => PanelIcon::Cursor,
        }
    }

    /// 完整名称（定制工具栏面板宫格内显示）。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Emoji => "表情",
            Self::Keyboards => "切换键盘",
            Self::Voice => "语音",
            Self::Symbols => "符号",
            Self::Clipboard => "剪贴板",
            Self::Translate => "翻译",
            Self::Resize => "键盘高度",
            Self::Phrases => "常用语",
            Self::SwitchInputMethod => "切换输入法",
            Self::Settings => "设置",
            Self::Edit => "编辑",
        }
    }

    /// 按持久化名字解析单个工具。
    pub fn from_key(name: &str) -> Option<Self> {
        match name.trim() {
            "EMOJI" => Some(Self::Emoji),
            "KEYBOARDS" => Some(Self::Keyboards),
            "VOICE" => Some(Self::Voice),
            "SYMBOLS" => Some(Self::Symbols),
            "CLIPBOARD" => Some(Self::Clipboard),
            "TRANSLATE" => Some(Self::Translate),
            "RESIZE" => Some(Self::Resize),
            "PHRASES" => Some(Self::Phrases),
            "SWITCH_INPUT_METHOD" => Some(Self::SwitchInputMethod),
            "SETTINGS" => Some(Self::Settings),
            "EDIT" => Some(Self::Edit),
            _ => None,
        }
    }

    /// 解析逗号分隔的持久化串；`None` 返回默认配置，空串返回空列表，去重且忽略未知项。
    pub fn parse_csv(value: Option<&str>) -> Vec<Self> {
        let Some(raw) = value else {
            return Self::DEFAULT.to_vec();
        };
        let mut out = Vec::new();
        for part in raw.split(',') {
            if let Some(tool) = Self::from_key(part)
                && !out.contains(&tool)
            {
                out.push(tool);
            }
        }
        out
    }

    /// 格式化成逗号分隔的持久化串。
    pub fn format_csv(tools: &[Self]) -> String {
        tools.iter().map(|t| t.key()).collect::<Vec<_>>().join(",")
    }

    /// 转成工具栏语义动作。
    pub const fn to_action(self) -> ToolbarAction {
        match self {
            Self::Emoji => ToolbarAction::Emoji,
            Self::Keyboards => ToolbarAction::LayoutPicker,
            Self::Voice => ToolbarAction::Voice,
            Self::Symbols => ToolbarAction::Symbols,
            Self::Clipboard => ToolbarAction::Clipboard,
            Self::Translate => ToolbarAction::Translate,
            Self::Resize => ToolbarAction::Resize,
            Self::Phrases => ToolbarAction::Phrases,
            Self::SwitchInputMethod => ToolbarAction::SwitchInputMethod,
            Self::Settings => ToolbarAction::Settings,
            Self::Edit => ToolbarAction::Edit,
        }
    }
}

/// 非组句态工具栏按钮语义动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarAction {
    /// 左端固定入口：打开功能面板（常用功能 + 键盘设置）。
    Functions,

    /// 打开布局切换面板（全键盘 / 九宫格 / 十四键 / 双拼 / 五笔 / 注音）。
    LayoutPicker,

    /// 打开符号分类面板。
    Symbols,

    /// 打开 Emoji 表情分类面板。
    Emoji,

    /// 打开文字编辑板（方向键 / 选字 / 复制粘贴）。
    Edit,

    /// 切换简体 / 繁体输出。
    ToggleTraditional,

    /// 启动语音输入。
    Voice,

    /// 打开剪贴板面板。
    Clipboard,

    /// 打开快捷翻译。
    Translate,

    /// 进入键盘高度调节模式。
    Resize,

    /// 打开常用语面板。
    Phrases,

    /// 切换系统输入法。
    SwitchInputMethod,

    /// 打开宿主设置页。
    Settings,

    /// 右端固定入口：收起软键盘。
    HideKeyboard,
}

/// 单个工具栏按钮的像素槽位。
#[derive(Debug, Clone)]
pub struct ToolbarButton {
    /// 按钮语义标签（用于无障碍播报）。
    pub label: &'static str,

    /// 对应的矢量图标（左端品牌标为 `None`）。
    pub icon: Option<PanelIcon>,

    /// 是否处于激活高亮态（如繁体已开启）。
    pub active: bool,

    /// 点击触发的语义动作。
    pub action: ToolbarAction,

    /// 左上角 x（像素）。
    pub x: f32,

    /// 左上角 y（像素）。
    pub y: f32,

    /// 宽度（像素）。
    pub width: f32,

    /// 高度（像素）。
    pub height: f32,
}

impl ToolbarButton {
    /// 像素点 `(px, py)` 是否落在本按钮内。
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }
}

/// 计算默认工具栏按钮布局（供单测使用，等价于 `toolbar_buttons_for(..., &ToolbarTool::DEFAULT, 0.0)`）。
#[cfg(test)]
pub fn toolbar_buttons(layout: &KeyboardLayout, traditional: bool) -> Vec<ToolbarButton> {
    toolbar_buttons_for(layout, &ToolbarTool::DEFAULT, traditional, 0.0).0
}

/// 工具栏浮起圆角卡片像素矩形 `(x, y, width, height)`。
pub fn toolbar_card_rect(layout: &KeyboardLayout) -> (f32, f32, f32, f32) {
    let scale = layout.scale;
    let w = layout.width_px as f32;
    let h = layout.strip_height_px;
    let inset = 6.0 * scale;
    let bottom_inset = 4.0 * scale;
    (
        inset,
        inset,
        (w - inset * 2.0).max(1.0),
        (h - inset - bottom_inset).max(1.0),
    )
}

/// 工具栏中间可滚动区像素范围 `(left_x, right_x)`。
pub fn toolbar_middle_range(layout: &KeyboardLayout) -> (f32, f32) {
    let w = layout.width_px as f32;
    let edge_w = (TOOLBAR_EDGE_PT * layout.scale).min(w * 0.25);
    (edge_w, (w - edge_w).max(edge_w))
}

/// 按自定义工具列表与水平滚动偏移计算工具栏按钮槽位，返回 `(buttons, max_scroll_px)`。
/// 两端固定 62dp（左品牌标、右收起图标），中间最多显示 5 格平分宽度，超出可横滑。
pub fn toolbar_buttons_for(
    layout: &KeyboardLayout,
    tools: &[ToolbarTool],
    _traditional: bool,
    scroll_px: f32,
) -> (Vec<ToolbarButton>, f32) {
    let w = layout.width_px as f32;
    let h = layout.strip_height_px;
    let (mid_left, mid_right) = toolbar_middle_range(layout);
    let edge_w = mid_left;
    let mid_w = (mid_right - mid_left).max(1.0);

    let mut out = Vec::with_capacity(tools.len() + 2);
    out.push(ToolbarButton {
        label: "功能",
        icon: None,
        active: false,
        action: ToolbarAction::Functions,
        x: 0.0,
        y: 0.0,
        width: edge_w,
        height: h,
    });

    let mut max_scroll = 0.0f32;
    if !tools.is_empty() {
        let visible = tools.len().clamp(1, TOOLBAR_VISIBLE_SLOTS) as f32;
        let slot_w = mid_w / visible;
        max_scroll = (slot_w * tools.len() as f32 - mid_w).max(0.0);
        let offset = scroll_px.clamp(0.0, max_scroll);
        for (i, &tool) in tools.iter().enumerate() {
            let x = mid_left + i as f32 * slot_w - offset;
            out.push(ToolbarButton {
                label: tool.label(),
                icon: Some(tool.icon()),
                active: false,
                action: tool.to_action(),
                x,
                y: 0.0,
                width: slot_w,
                height: h,
            });
        }
    }

    out.push(ToolbarButton {
        label: "收起键盘",
        icon: Some(PanelIcon::Hide),
        active: false,
        action: ToolbarAction::HideKeyboard,
        x: mid_right,
        y: 0.0,
        width: (w - mid_right).max(1.0),
        height: h,
    });

    (out, max_scroll)
}

/// 高度调节手柄右侧「完成」胶囊按钮矩形 `(x, y, width, height)`。
pub fn resize_done_rect(layout: &KeyboardLayout) -> (f32, f32, f32, f32) {
    let scale = layout.scale;
    let w = layout.width_px as f32;
    let cy = layout.strip_height_px * 0.5;
    let left = (w - 76.0 * scale).max(0.0);
    let right = (w - 12.0 * scale).max(left + 1.0);
    let top = (cy - 15.0 * scale).max(2.0 * scale);
    let height = (30.0 * scale).min((layout.strip_height_px - 4.0 * scale).max(1.0));
    (left, top, right - left, height)
}

/// 计算组句态候选条右端「展开候选网格」按钮矩形 `(x, y, width, height)`。
pub fn expand_button_rect(layout: &KeyboardLayout) -> (f32, f32, f32, f32) {
    let btn_w = (EXPAND_BUTTON_PT * layout.scale).min(layout.width_px as f32 * 0.2);
    let x = (layout.width_px as f32 - btn_w).max(0.0);
    (x, 0.0, btn_w, layout.strip_height_px)
}
