//! 单根活跃手指的跟踪目标与状态。

/// 划键方向（字母/数字键只认 `Up`，删除键同时支持 `Up` 清空、`Down` 删整行、`Left` 删一词）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlickDir {
    #[default]
    None,
    Up,
    Down,
    Left,
}

/// 拖删步数记账：目标步数只由「离按下点的总位移」与格宽算出，与 MOVE 采样密度无关。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DragLedger {
    /// 已经做到第几步（往左删为正，往右放回可减到 0 或负）。
    applied: i32,
}

impl DragLedger {
    /// 整数格截断，向零取整；右移为正、左移为负。
    pub fn steps_of(dx: f32, step: f32) -> i32 {
        if step <= 0.0 { 0 } else { (dx / step) as i32 }
    }

    /// 清掉上一笔的账。
    pub fn reset(&mut self) {
        self.applied = 0;
    }

    /// 手指滑到 `steps` 格（左负右正）：返回本次增量，正数往左删、负数往右放回、0 不动。
    pub fn delta(&mut self, steps: i32) -> i32 {
        let wanted = -steps;
        let delta = wanted - self.applied;
        if delta != 0 {
            self.applied = wanted;
        }
        delta
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum PointerTarget {
    /// 按在某个键帽上。
    Key {
        /// 当前命中的键帽 id。
        key_id: usize,

        /// 按下时的 x 像素坐标（用于划键扇形判定、空格横滑与删除键横拖基准）。
        down_x: f32,

        /// 按下时的 y 像素坐标（用于划键扇形判定）。
        down_y: f32,

        /// 当前已达阈值的划键方向（`FlickDir::None` 表示未触发划键）。
        flick_dir: FlickDir,

        /// 是否已偏离划键扇形或已被长按连删/拖删接管（一旦置真本笔不再当划键）。
        flick_broken: bool,

        /// 空格键是否已进入横向移动光标模式。
        cursor_mode: bool,

        /// 空格横滑上一次触发步进的 x 像素锚点。
        cursor_anchor_x: f32,

        /// 删除键是否已进入横向左拖删词 / 右滑放回模式。
        delete_drag: bool,

        /// 删除键左拖的步数记账。
        delete_ledger: DragLedger,

        /// 是否已经提前触发（例如双指重叠时被后一指抢先触发，或退格按下即触发）。
        triggered: bool,
    },

    /// 按在九宫格/数字键盘左侧栏条目上。
    Side {
        /// 条目下标。
        index: usize,
    },

    /// 按在候选条上（支持点击选词或水平拖拽滚动）。
    Strip {
        /// 按下时的 x 像素坐标。
        start_x: f32,

        /// 按下时的候选条滚动偏移（像素）。
        start_scroll: f32,

        /// 按下时命中的候选下标。
        down_candidate: Option<usize>,

        /// 是否已转为水平滚动（超过拖拽阈值后抬手不选词）。
        dragged: bool,

        /// 上一次移动样本 x（用于估算松手惯性速度）。
        last_x: f32,

        /// 上一次移动样本时间戳（ms）。
        last_ms: u64,

        /// 平滑后的水平滚动速度（px/s，正值表示 scroll_px 增大）。
        velocity_px_s: f32,
    },
}
