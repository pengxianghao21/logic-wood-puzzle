// 动画和拖拽状态

use super::block::{Block, BlockType};
use super::board::BoardPos;

/// 拖拽状态
#[derive(Clone, Debug)]
pub struct DragState {
    pub block_id: usize,
    pub block: Block,
    pub cursor_pos: (f32, f32),
    pub snap_pos: Option<BoardPos>,
    pub from_board: bool,
    /// 从托盘拾取时的原始索引，用于取消拖拽时插回原位
    pub tray_index: Option<usize>,
}

/// 提示高亮状态（四级提示的视觉载体，LOG-8）。
/// L1=Nudge（高亮最受约束格子），L2=Direction（高亮托盘积木），
/// L3=Exact（高亮精确放置）。
#[derive(Clone, Debug)]
pub enum HintHighlight {
    /// L1: 高亮棋盘上最受约束的空格区域（不揭示积木/位置）。
    Nudge { cells: Vec<BoardPos> },
    /// L2: 高亮托盘中建议先处理的积木（揭示类型，不揭示位置）。
    Direction { block_id: usize, block_type: BlockType },
    /// L3: 高亮精确放置位置。
    Exact {
        block_id: usize,
        block: Block,
        origin: BoardPos,
    },
}

/// 求解动画状态
#[derive(Clone, Debug)]
pub struct SolutionAnimation {
    pub steps: Vec<(usize, BoardPos, Block)>,
    pub current_step: usize,
}

/// 撤销/重做动作
#[derive(Clone, Debug)]
pub enum UndoAction {
    /// 放置积木到底盘 (block_id, block, origin, tray_index)
    Place {
        block_id: usize,
        block: Block,
        origin: BoardPos,
        tray_index: usize,
    },
    /// 从底盘移除积木回托盘 (block_id, block, origin)
    Remove {
        block_id: usize,
        block: Block,
        origin: BoardPos,
    },
}

/// 放置动画状态
#[derive(Clone, Debug)]
pub struct PlaceAnimation {
    /// 刚放置的积木 ID
    pub block_id: usize,
    /// 动画剩余帧数
    pub frames_remaining: u32,
}

/// 胜利粒子
#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub color: iced::Color,
    pub life: f32, // 0.0 ~ 1.0
}

/// 胜利粒子动画状态
#[derive(Clone, Debug)]
pub struct WinAnimation {
    pub particles: Vec<Particle>,
    pub frames_remaining: u32,
}
