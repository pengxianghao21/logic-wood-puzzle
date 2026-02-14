// Game module: 游戏模式管理、状态机

use crate::block::{Block, BlockType};
use crate::board::{Board, BoardPos};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// 游戏模式
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GameMode {
    FullBoard,
    Ladder(LadderLevel),
    FreePlay,
}

/// 阶梯闯关级别
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LadderLevel {
    Level1, // 6×4 = 24 cells
    Level2, // 6×6 = 36 cells
    Level3, // 6×9 = 54 cells
    Level4, // 6×10 = 60 cells
    Level5, // 6×11 = 66 cells (full)
}

/// 游戏阶段
#[derive(Clone, Debug, PartialEq)]
pub enum GamePhase {
    ModeSelection,
    Playing,
    Won,
}

/// 语言
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Language {
    Chinese,
    English,
}

/// 多语言字符串表
pub struct I18n;

impl I18n {
    pub fn t(lang: &Language, key: &str) -> &'static str {
        match (lang, key) {
            (Language::Chinese, "title") => "益智木质拼图",
            (Language::English, "title") => "Logic Wood Puzzle",
            (Language::Chinese, "select_mode") => "选择游戏模式",
            (Language::English, "select_mode") => "Select Game Mode",
            (Language::Chinese, "full_board") => "全盘挑战 (6x11)",
            (Language::English, "full_board") => "Full Board (6x11)",
            (Language::Chinese, "ladder") => "阶梯闯关",
            (Language::English, "ladder") => "Ladder Challenge",
            (Language::Chinese, "free_play") => "自由拼图",
            (Language::English, "free_play") => "Free Play",
            (Language::Chinese, "reset") => "重置",
            (Language::English, "reset") => "Reset",
            (Language::Chinese, "new_game") => "新游戏",
            (Language::English, "new_game") => "New Game",
            (Language::Chinese, "hint") => "提示",
            (Language::English, "hint") => "Hint",
            (Language::Chinese, "solution") => "解法",
            (Language::English, "solution") => "Solve",
            (Language::Chinese, "undo") => "撤销",
            (Language::English, "undo") => "Undo",
            (Language::Chinese, "redo") => "重做",
            (Language::English, "redo") => "Redo",
            (Language::Chinese, "next_level") => "下一关",
            (Language::English, "next_level") => "Next Level",
            (Language::Chinese, "congrats") => "恭喜你完成拼图!",
            (Language::English, "congrats") => "Congratulations! Puzzle Complete!",
            (Language::Chinese, "tray") => "积木托盘",
            (Language::English, "tray") => "Block Tray",
            (Language::Chinese, "no_solution") => "当前布局无法完成，请尝试调整已放置的积木",
            (Language::English, "no_solution") => "No solution found. Try rearranging placed blocks.",
            (Language::Chinese, "board_full") => "底盘已满",
            (Language::English, "board_full") => "Board is full",
            #[cfg(target_os = "macos")]
            (Language::Chinese, "controls") => "R: 旋转  F: 翻转  右键: 移除积木  Cmd+Z: 撤销",
            #[cfg(not(target_os = "macos"))]
            (Language::Chinese, "controls") => "R: 旋转  F: 翻转  右键: 移除积木  Ctrl+Z: 撤销",
            #[cfg(target_os = "macos")]
            (Language::English, "controls") => "R: Rotate  F: Flip  Right-click: Remove  Cmd+Z: Undo",
            #[cfg(not(target_os = "macos"))]
            (Language::English, "controls") => "R: Rotate  F: Flip  Right-click: Remove  Ctrl+Z: Undo",
            (Language::Chinese, "full_challenge") => "全盘挑战",
            (Language::English, "full_challenge") => "Full Board",
            (Language::Chinese, "free") => "自由拼图",
            (Language::English, "free") => "Free Play",
            (Language::Chinese, "best_time") => "最佳",
            (Language::English, "best_time") => "Best",
            (Language::Chinese, "lang_toggle") => "EN",
            (Language::English, "lang_toggle") => "中文",
            (Language::Chinese, "continue") => "继续游戏",
            (Language::English, "continue") => "Continue",
            (Language::Chinese, "sound_on") => "音效: 开",
            (Language::English, "sound_on") => "Sound: ON",
            (Language::Chinese, "sound_off") => "音效: 关",
            (Language::English, "sound_off") => "Sound: OFF",
            (Language::Chinese, "placed_count") => "已放置",
            (Language::English, "placed_count") => "Placed",
            (Language::Chinese, "remaining") => "剩余",
            (Language::English, "remaining") => "Left",
            (Language::Chinese, "attempts") => "尝试",
            (Language::English, "attempts") => "Tries",
            (Language::Chinese, "hints_used") => "提示",
            (Language::English, "hints_used") => "Hints",
            (Language::Chinese, "help_title") => "快捷键说明",
            (Language::English, "help_title") => "Keyboard Shortcuts",
            #[cfg(target_os = "macos")]
            (Language::Chinese, "help_content") => {
                "R: 旋转积木  F: 翻转积木\n右键: 移除积木到托盘\nCmd+Z: 撤销  Cmd+Shift+Z: 重做\nH: 显示/隐藏此帮助"
            }
            #[cfg(not(target_os = "macos"))]
            (Language::Chinese, "help_content") => {
                "R: 旋转积木  F: 翻转积木\n右键: 移除积木到托盘\nCtrl+Z: 撤销  Ctrl+Shift+Z: 重做\nH: 显示/隐藏此帮助"
            }
            #[cfg(target_os = "macos")]
            (Language::English, "help_content") => {
                "R: Rotate  F: Flip\nRight-click: Remove block\nCmd+Z: Undo  Cmd+Shift+Z: Redo\nH: Toggle this help"
            }
            #[cfg(not(target_os = "macos"))]
            (Language::English, "help_content") => {
                "R: Rotate  F: Flip\nRight-click: Remove block\nCtrl+Z: Undo  Ctrl+Shift+Z: Redo\nH: Toggle this help"
            }
            (Language::Chinese, "creative") => "创意拼图",
            (Language::English, "creative") => "Creative Mode",
            (Language::Chinese, "select_pattern") => "选择图案",
            (Language::English, "select_pattern") => "Select Pattern",
            (Language::Chinese, "creative_complete") => "图案完成!",
            (Language::English, "creative_complete") => "Pattern Complete!",
            (Language::Chinese, "back") => "返回",
            (Language::English, "back") => "Back",
            _ => "???",
        }
    }

    pub fn level_name(lang: &Language, level: &LadderLevel) -> &'static str {
        match (lang, level) {
            (Language::Chinese, LadderLevel::Level1) => "第1关 (6x4)",
            (Language::English, LadderLevel::Level1) => "Lv1 (6x4)",
            (Language::Chinese, LadderLevel::Level2) => "第2关 (6x6)",
            (Language::English, LadderLevel::Level2) => "Lv2 (6x6)",
            (Language::Chinese, LadderLevel::Level3) => "第3关 (6x9)",
            (Language::English, LadderLevel::Level3) => "Lv3 (6x9)",
            (Language::Chinese, LadderLevel::Level4) => "第4关 (6x10)",
            (Language::English, LadderLevel::Level4) => "Lv4 (6x10)",
            (Language::Chinese, LadderLevel::Level5) => "第5关 (6x11)",
            (Language::English, LadderLevel::Level5) => "Lv5 (6x11)",
        }
    }
}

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

/// 提示高亮状态
#[derive(Clone, Debug)]
pub struct HintHighlight {
    pub block_id: usize,
    pub block: Block,
    pub origin: BoardPos,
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

/// 创意模式图案
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CreativePattern {
    Robot,
    Flower,
    Rocket,
    Heart,
    House,
}

impl CreativePattern {
    /// 所有可用图案
    pub fn all() -> Vec<CreativePattern> {
        vec![
            CreativePattern::Robot,
            CreativePattern::Flower,
            CreativePattern::Rocket,
            CreativePattern::Heart,
            CreativePattern::House,
        ]
    }

    /// 图案名称
    pub fn name(&self, lang: &Language) -> &'static str {
        match (lang, self) {
            (Language::Chinese, CreativePattern::Robot) => "机器人",
            (Language::English, CreativePattern::Robot) => "Robot",
            (Language::Chinese, CreativePattern::Flower) => "小花",
            (Language::English, CreativePattern::Flower) => "Flower",
            (Language::Chinese, CreativePattern::Rocket) => "火箭",
            (Language::English, CreativePattern::Rocket) => "Rocket",
            (Language::Chinese, CreativePattern::Heart) => "爱心",
            (Language::English, CreativePattern::Heart) => "Heart",
            (Language::Chinese, CreativePattern::House) => "小屋",
            (Language::English, CreativePattern::House) => "House",
        }
    }

    /// 图案的目标格子（在 6×11 底盘上的坐标）
    /// 返回需要填充的 (row, col) 列表
    pub fn target_cells(&self) -> Vec<(usize, usize)> {
        match self {
            CreativePattern::Robot => {
                // 机器人造型 (约 50 格)
                // 头部 (rows 0-1, cols 3-7)
                let mut cells = Vec::new();
                for c in 3..=7 {
                    cells.push((0, c));
                    cells.push((1, c));
                }
                // 身体 (rows 2-4, cols 2-8)
                for r in 2..=4 {
                    for c in 2..=8 {
                        cells.push((r, c));
                    }
                }
                // 腿 (row 5, cols 3-4 and 6-7)
                for c in 3..=4 {
                    cells.push((5, c));
                }
                for c in 6..=7 {
                    cells.push((5, c));
                }
                // 手臂 (rows 2-3, cols 0-1 and 9-10)
                for r in 2..=3 {
                    cells.push((r, 0));
                    cells.push((r, 1));
                }
                for r in 2..=3 {
                    cells.push((r, 9));
                    cells.push((r, 10));
                }
                cells
            }
            CreativePattern::Flower => {
                // 花朵造型 (约 45 格)
                let mut cells = Vec::new();
                // 花瓣上 (rows 0-1, cols 4-6)
                for c in 4..=6 {
                    cells.push((0, c));
                    cells.push((1, c));
                }
                // 花瓣左 (rows 2-3, cols 2-3)
                for r in 2..=3 {
                    for c in 2..=3 {
                        cells.push((r, c));
                    }
                }
                // 花心 (rows 2-3, cols 4-6)
                for r in 2..=3 {
                    for c in 4..=6 {
                        cells.push((r, c));
                    }
                }
                // 花瓣右 (rows 2-3, cols 7-8)
                for r in 2..=3 {
                    for c in 7..=8 {
                        cells.push((r, c));
                    }
                }
                // 花瓣下 (rows 4, cols 4-6)
                for c in 4..=6 {
                    cells.push((4, c));
                }
                // 茎 (row 5, col 5)
                cells.push((5, 5));
                // 叶子 (row 5, cols 3-4 and 6-7)
                cells.push((5, 3));
                cells.push((5, 4));
                cells.push((5, 6));
                cells.push((5, 7));
                cells
            }
            CreativePattern::Rocket => {
                // 火箭造型 (约 42 格)
                let mut cells = Vec::new();
                // 尖头 (row 0, cols 4-6)
                for c in 4..=6 {
                    cells.push((0, c));
                }
                // 机身 (rows 1-3, cols 3-7)
                for r in 1..=3 {
                    for c in 3..=7 {
                        cells.push((r, c));
                    }
                }
                // 尾翼 (row 4, cols 2-8)
                for c in 2..=8 {
                    cells.push((4, c));
                }
                // 火焰 (row 5, cols 4-6)
                for c in 4..=6 {
                    cells.push((5, c));
                }
                // 侧翼 (row 4, cols 1 and 9)
                cells.push((4, 1));
                cells.push((4, 9));
                cells
            }
            CreativePattern::Heart => {
                // 爱心造型 (约 40 格)
                let mut cells = Vec::new();
                // 上部两个弧 (row 0, cols 1-3 and 6-8)
                for c in 1..=3 {
                    cells.push((0, c));
                }
                for c in 6..=8 {
                    cells.push((0, c));
                }
                // 中上 (row 1, cols 0-9)
                for c in 0..=9 {
                    cells.push((1, c));
                }
                // 中 (row 2, cols 0-9)
                for c in 0..=9 {
                    cells.push((2, c));
                }
                // 收窄 (row 3, cols 1-8)
                for c in 1..=8 {
                    cells.push((3, c));
                }
                // 再收窄 (row 4, cols 2-7)
                for c in 2..=7 {
                    cells.push((4, c));
                }
                // 尖底 (row 5, cols 3-6)
                for c in 3..=6 {
                    cells.push((5, c));
                }
                cells
            }
            CreativePattern::House => {
                // 小屋造型 (约 48 格)
                let mut cells = Vec::new();
                // 屋顶尖 (row 0, cols 4-6)
                for c in 4..=6 {
                    cells.push((0, c));
                }
                // 屋顶 (row 1, cols 2-8)
                for c in 2..=8 {
                    cells.push((1, c));
                }
                // 墙壁 (rows 2-4, cols 1-9)
                for r in 2..=4 {
                    for c in 1..=9 {
                        cells.push((r, c));
                    }
                }
                // 地基 (row 5, cols 1-9)
                for c in 1..=9 {
                    cells.push((5, c));
                }
                cells
            }
        }
    }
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

/// 游戏状态
#[derive(Clone, Debug)]
pub struct GameState {
    pub phase: GamePhase,
    pub mode: GameMode,
    pub board: Board,
    pub tray_blocks: Vec<(usize, Block)>,
    pub dragging: Option<DragState>,
    pub selected_block: Option<usize>,
    /// 提示高亮
    pub hint_highlight: Option<HintHighlight>,
    /// 求解动画
    pub solution_anim: Option<SolutionAnimation>,
    /// 状态消息（如"无解"提示）
    pub status_message: Option<String>,
    /// 撤销栈
    pub undo_stack: Vec<UndoAction>,
    /// 重做栈
    pub redo_stack: Vec<UndoAction>,
    /// 计时器开始时间
    pub start_time: Option<Instant>,
    /// 已用时间（秒）
    pub elapsed_secs: f64,
    /// 各模式最佳成绩（秒）
    pub best_times: std::collections::HashMap<String, f64>,
    /// 语言
    pub language: Language,
    /// CJK 字体是否可用
    pub cjk_available: bool,
    /// 音效开关
    pub sound_enabled: bool,
    /// 本局使用提示次数
    pub hint_count: u32,
    /// 本局放置尝试次数（含失败）
    pub attempt_count: u32,
    /// 是否显示快捷键帮助
    pub show_help: bool,
    /// 创意模式当前图案
    pub creative_pattern: Option<CreativePattern>,
    /// 放置成功微弹动画
    pub place_anim: Option<PlaceAnimation>,
    /// 胜利粒子动画
    pub win_anim: Option<WinAnimation>,
}

impl GameState {
    /// 创建新游戏状态（模式选择阶段）
    pub fn new() -> Self {
        let best_times = Self::load_best_times();
        GameState {
            phase: GamePhase::ModeSelection,
            mode: GameMode::FullBoard,
            board: Board::new(12),
            tray_blocks: Vec::new(),
            dragging: None,
            selected_block: None,
            hint_highlight: None,
            solution_anim: None,
            status_message: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            start_time: None,
            elapsed_secs: 0.0,
            best_times,
            language: Language::Chinese,
            cjk_available: false,
            sound_enabled: true,
            hint_count: 0,
            attempt_count: 0,
            show_help: false,
            creative_pattern: None,
            place_anim: None,
            win_anim: None,
        }
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

impl GameState {
    /// 根据模式初始化游戏
    pub fn start_game(&mut self, mode: GameMode) {
        self.mode = mode.clone();
        self.phase = GamePhase::Playing;
        self.dragging = None;
        self.selected_block = None;
        self.hint_highlight = None;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = Some(Instant::now());
        self.elapsed_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.show_help = false;
        self.creative_pattern = None;
        self.place_anim = None;
        self.win_anim = None;

        let (active_cols, blocks) = match &mode {
            GameMode::FullBoard => (11, Block::create_inventory()),
            GameMode::Ladder(level) => {
                let (cols, blocks) = Self::ladder_config(level);
                (cols, blocks)
            }
            GameMode::FreePlay => (11, Block::create_inventory()),
        };

        self.board = Board::new(active_cols);
        self.tray_blocks = blocks.into_iter().enumerate().collect();
    }

    /// 获取阶梯闯关各级别的配置（active_cols, 积木子集）
    fn ladder_config(level: &LadderLevel) -> (usize, Vec<Block>) {
        match level {
            LadderLevel::Level1 => {
                // 6×4 = 24 cells
                // 2×C(4) + 4×D(3) = 8 + 12 = 20, + B(4) = 24
                let blocks = vec![
                    Block::new(BlockType::C),
                    Block::new(BlockType::C),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::B),
                ];
                (4, blocks)
            }
            LadderLevel::Level2 => {
                // 6×6 = 36 cells
                // 2×A(3) + 2×C(4) + 2×E(4) + 1×F(4) + 1×G(4) + 1×J(5) + 1×Filler(1) = 6+8+8+4+4+5+1 = 36
                let blocks = vec![
                    Block::new(BlockType::A),
                    Block::new(BlockType::A),
                    Block::new(BlockType::C),
                    Block::new(BlockType::C),
                    Block::new(BlockType::E),
                    Block::new(BlockType::E),
                    Block::new(BlockType::F),
                    Block::new(BlockType::G),
                    Block::new(BlockType::J),
                    Block::new(BlockType::Filler),
                ];
                (6, blocks)
            }
            LadderLevel::Level3 => {
                // 6×9 = 54 cells
                // 2×A(3) + 2×B(4) + 2×C(4) + 2×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 2×H(4) + 1×I(2) + 1×Filler(1)
                // = 6+8+8+6+8+4+4+8+2+1 = 55... need adjustment
                // Let's use: 2×A(3) + 2×B(4) + 2×C(4) + 2×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 2×H(4) + 1×I(2)
                // = 6+8+8+6+8+4+4+8+2 = 54
                let blocks = vec![
                    Block::new(BlockType::A),
                    Block::new(BlockType::A),
                    Block::new(BlockType::B),
                    Block::new(BlockType::B),
                    Block::new(BlockType::C),
                    Block::new(BlockType::C),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::E),
                    Block::new(BlockType::E),
                    Block::new(BlockType::F),
                    Block::new(BlockType::G),
                    Block::new(BlockType::H),
                    Block::new(BlockType::H),
                    Block::new(BlockType::I),
                ];
                (9, blocks)
            }
            LadderLevel::Level4 => {
                // 6×10 = 60 cells
                // 2×A(3) + 2×B(4) + 2×C(4) + 3×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 2×H(4) + 1×I(2) + 1×J(5) + 1×Filler(1)
                // = 6+8+8+9+8+4+4+8+2+5+1 = 63... adjust
                // 2×A(3) + 2×B(4) + 2×C(4) + 4×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 1×I(2)
                // = 6+8+8+12+8+4+4+2 = 52... need 60
                // Use: 2×A(3) + 2×B(4) + 2×C(4) + 2×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 2×H(4) + 1×I(2) + 1×J(5) + 1×Filler(1)
                // = 6+8+8+6+8+4+4+8+2+5+1 = 60
                let blocks = vec![
                    Block::new(BlockType::A),
                    Block::new(BlockType::A),
                    Block::new(BlockType::B),
                    Block::new(BlockType::B),
                    Block::new(BlockType::C),
                    Block::new(BlockType::C),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::E),
                    Block::new(BlockType::E),
                    Block::new(BlockType::F),
                    Block::new(BlockType::G),
                    Block::new(BlockType::H),
                    Block::new(BlockType::H),
                    Block::new(BlockType::I),
                    Block::new(BlockType::J),
                    Block::new(BlockType::Filler),
                ];
                (10, blocks)
            }
            LadderLevel::Level5 => {
                // 6×11 = 66 cells — same as full board
                (11, Block::create_inventory())
            }
        }
    }

    /// 重置当前游戏：清空底盘，恢复托盘
    pub fn reset(&mut self) {
        let mode = self.mode.clone();
        self.start_game(mode);
    }

    /// 新游戏：返回模式选择界面
    pub fn new_game(&mut self) {
        self.phase = GamePhase::ModeSelection;
        self.board.clear();
        self.tray_blocks.clear();
        self.dragging = None;
        self.selected_block = None;
        self.hint_highlight = None;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = None;
        self.elapsed_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.show_help = false;
        self.creative_pattern = None;
        self.place_anim = None;
        self.win_anim = None;
    }

    /// 启动创意模式
    pub fn start_creative(&mut self, pattern: CreativePattern) {
        self.mode = GameMode::FreePlay;
        self.phase = GamePhase::Playing;
        self.dragging = None;
        self.selected_block = None;
        self.hint_highlight = None;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = Some(Instant::now());
        self.elapsed_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.show_help = false;
        self.place_anim = None;
        self.win_anim = None;
        self.creative_pattern = Some(pattern);

        self.board = Board::new(11);
        self.tray_blocks = Block::create_inventory().into_iter().enumerate().collect();
    }

    /// 检查创意模式是否完成（图案区域全部填满）
    pub fn check_creative_complete(&self) -> bool {
        if let Some(ref pattern) = self.creative_pattern {
            let targets = pattern.target_cells();
            targets
                .iter()
                .all(|&(r, c)| r < self.board.rows && c < self.board.active_cols && self.board.grid[r][c].is_some())
        } else {
            false
        }
    }

    /// 生成胜利粒子
    pub fn spawn_win_particles(&mut self) {
        let mut particles = Vec::new();
        let colors = [
            iced::Color::from_rgb(0.85, 0.25, 0.25),
            iced::Color::from_rgb(0.90, 0.55, 0.20),
            iced::Color::from_rgb(0.90, 0.80, 0.30),
            iced::Color::from_rgb(0.40, 0.75, 0.40),
            iced::Color::from_rgb(0.30, 0.75, 0.75),
            iced::Color::from_rgb(0.30, 0.45, 0.80),
            iced::Color::from_rgb(0.60, 0.35, 0.75),
            iced::Color::from_rgb(0.90, 0.55, 0.70),
        ];
        let center_x = 24.0 + (self.board.active_cols as f32 * 45.0) / 2.0;
        let center_y = 14.0 + (self.board.rows as f32 * 45.0) / 2.0;
        let mut seed: u32 = 12345;
        for i in 0..60 {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let angle = (i as f32 / 60.0) * std::f32::consts::TAU + (seed % 100) as f32 * 0.01;
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let speed = 1.5 + (seed % 100) as f32 * 0.03;
            particles.push(Particle {
                x: center_x,
                y: center_y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                color: colors[i % colors.len()],
                life: 1.0,
            });
        }
        self.win_anim = Some(WinAnimation {
            particles,
            frames_remaining: 90,
        });
    }

    /// 更新粒子动画
    pub fn tick_win_anim(&mut self) {
        if let Some(ref mut anim) = self.win_anim {
            anim.frames_remaining = anim.frames_remaining.saturating_sub(1);
            for p in &mut anim.particles {
                p.x += p.vx;
                p.y += p.vy;
                p.vy += 0.05; // 重力
                p.life -= 1.0 / 90.0;
            }
            anim.particles.retain(|p| p.life > 0.0);
            if anim.frames_remaining == 0 {
                self.win_anim = None;
            }
        }
    }

    /// 获取当前活跃底盘面积
    pub fn active_area(&self) -> usize {
        self.board.rows * self.board.active_cols
    }

    /// 获取托盘中积木的总面积
    pub fn tray_total_area(&self) -> usize {
        self.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum()
    }

    /// 更新计时器
    pub fn tick_timer(&mut self) {
        if let Some(start) = self.start_time {
            self.elapsed_secs = start.elapsed().as_secs_f64();
        }
    }

    /// 格式化已用时间
    pub fn format_elapsed(&self) -> String {
        let secs = self.elapsed_secs as u64;
        let mins = secs / 60;
        let s = secs % 60;
        format!("{mins:02}:{s:02}")
    }

    /// 模式的字符串 key（用于 best_times）
    pub fn mode_key(mode: &GameMode) -> String {
        match mode {
            GameMode::FullBoard => "full".to_string(),
            GameMode::Ladder(level) => format!("ladder_{level:?}"),
            GameMode::FreePlay => "free".to_string(),
        }
    }

    /// 记录完成时间，如果是最佳成绩则更新
    pub fn record_completion(&mut self) {
        let key = Self::mode_key(&self.mode);
        let elapsed = self.elapsed_secs;
        let is_best = match self.best_times.get(&key) {
            Some(&prev) => elapsed < prev,
            None => true,
        };
        if is_best {
            self.best_times.insert(key, elapsed);
            Self::save_best_times(&self.best_times);
        }
    }

    /// 获取当前模式的最佳成绩
    pub fn best_time_for_current(&self) -> Option<f64> {
        let key = Self::mode_key(&self.mode);
        self.best_times.get(&key).copied()
    }

    /// 撤销上一步操作
    pub fn undo(&mut self) {
        if let Some(action) = self.undo_stack.pop() {
            match action.clone() {
                UndoAction::Place {
                    block_id,
                    block: _,
                    origin: _,
                    tray_index,
                } => {
                    // 撤销放置 = 从底盘移除，放回托盘
                    if let Some(placed) = self.board.remove_block(block_id) {
                        let idx = tray_index.min(self.tray_blocks.len());
                        self.tray_blocks.insert(idx, (placed.block_id, placed.block));
                    }
                }
                UndoAction::Remove {
                    block_id,
                    block,
                    origin,
                } => {
                    // 撤销移除 = 放回底盘，从托盘移除
                    if self.board.try_place(block_id, &block, origin) {
                        if let Some(idx) = self.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                            self.tray_blocks.remove(idx);
                        }
                    }
                }
            }
            self.redo_stack.push(action);
            // 撤销后如果之前是 Won 状态，回到 Playing
            if self.phase == GamePhase::Won {
                self.phase = GamePhase::Playing;
            }
        }
    }

    /// 重做上一步撤销的操作
    pub fn redo(&mut self) {
        if let Some(action) = self.redo_stack.pop() {
            match action.clone() {
                UndoAction::Place {
                    block_id,
                    block,
                    origin,
                    tray_index: _,
                } => {
                    // 重做放置 = 放到底盘，从托盘移除
                    if let Some(idx) = self.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                        self.tray_blocks.remove(idx);
                    }
                    self.board.try_place(block_id, &block, origin);
                    if self.mode != GameMode::FreePlay && self.board.is_full() {
                        self.phase = GamePhase::Won;
                    }
                }
                UndoAction::Remove {
                    block_id,
                    block: _,
                    origin: _,
                } => {
                    // 重做移除 = 从底盘移除，放回托盘
                    if let Some(placed) = self.board.remove_block(block_id) {
                        self.tray_blocks.push((placed.block_id, placed.block));
                    }
                }
            }
            self.undo_stack.push(action);
        }
    }

    /// 切换语言
    pub fn toggle_language(&mut self) {
        self.language = match self.language {
            Language::Chinese => Language::English,
            Language::English => Language::Chinese,
        };
    }

    /// 获取持久化目录
    fn data_dir() -> Option<std::path::PathBuf> {
        dirs::data_dir().map(|d| d.join("logic-wood-puzzle"))
    }

    /// 检查是否有存档
    pub fn data_dir_has_save() -> bool {
        Self::data_dir()
            .map(|dir| dir.join("save.json").exists())
            .unwrap_or(false)
    }

    /// 加载最佳成绩
    fn load_best_times() -> std::collections::HashMap<String, f64> {
        Self::data_dir()
            .and_then(|dir| {
                let path = dir.join("best_times.json");
                std::fs::read_to_string(path).ok()
            })
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// 保存最佳成绩
    fn save_best_times(times: &std::collections::HashMap<String, f64>) {
        if let Some(dir) = Self::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("best_times.json");
            if let Ok(json) = serde_json::to_string_pretty(times) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    /// 保存游戏状态
    pub fn save_game(&self) {
        if let Some(dir) = Self::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let save = SaveData {
                mode: self.mode.clone(),
                board_active_cols: self.board.active_cols,
                placed: self
                    .board
                    .placed_blocks
                    .iter()
                    .map(|pb| SavedPlacement {
                        block_id: pb.block_id,
                        block_type: pb.block.block_type,
                        rotation: pb.block.rotation,
                        flipped: pb.block.flipped,
                        origin_row: pb.origin.row,
                        origin_col: pb.origin.col,
                    })
                    .collect(),
                tray: self
                    .tray_blocks
                    .iter()
                    .map(|(id, b)| SavedTrayBlock {
                        block_id: *id,
                        block_type: b.block_type,
                        rotation: b.rotation,
                        flipped: b.flipped,
                    })
                    .collect(),
                elapsed_secs: self.elapsed_secs,
                language: self.language.clone(),
            };
            let path = dir.join("save.json");
            if let Ok(json) = serde_json::to_string_pretty(&save) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    /// 加载游戏状态
    pub fn load_game(&mut self) -> bool {
        let save: SaveData = match Self::data_dir()
            .and_then(|dir| std::fs::read_to_string(dir.join("save.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
        {
            Some(s) => s,
            None => return false,
        };

        self.mode = save.mode.clone();
        self.phase = GamePhase::Playing;
        self.board = Board::new(save.board_active_cols);
        self.language = save.language;
        self.elapsed_secs = save.elapsed_secs;
        // 恢复 start_time 使计时器从保存的时间继续
        self.start_time = Some(Instant::now() - std::time::Duration::from_secs_f64(save.elapsed_secs));

        // 恢复已放置的积木
        for sp in &save.placed {
            let mut block = Block::new(sp.block_type);
            block.rotation = sp.rotation;
            block.flipped = sp.flipped;
            block.apply_transform();
            let origin = BoardPos {
                row: sp.origin_row,
                col: sp.origin_col,
            };
            self.board.try_place(sp.block_id, &block, origin);
        }

        // 恢复托盘
        self.tray_blocks = save
            .tray
            .iter()
            .map(|st| {
                let mut block = Block::new(st.block_type);
                block.rotation = st.rotation;
                block.flipped = st.flipped;
                block.apply_transform();
                (st.block_id, block)
            })
            .collect();

        self.undo_stack.clear();
        self.redo_stack.clear();
        self.dragging = None;
        self.hint_highlight = None;
        self.solution_anim = None;
        self.status_message = None;

        // 删除存档文件
        if let Some(dir) = Self::data_dir() {
            let _ = std::fs::remove_file(dir.join("save.json"));
        }

        true
    }
}

/// 存档数据结构
#[derive(Serialize, Deserialize)]
struct SaveData {
    mode: GameMode,
    board_active_cols: usize,
    placed: Vec<SavedPlacement>,
    tray: Vec<SavedTrayBlock>,
    elapsed_secs: f64,
    language: Language,
}

#[derive(Serialize, Deserialize)]
struct SavedPlacement {
    block_id: usize,
    block_type: BlockType,
    rotation: u8,
    flipped: bool,
    origin_row: usize,
    origin_col: usize,
}

#[derive(Serialize, Deserialize)]
struct SavedTrayBlock {
    block_id: usize,
    block_type: BlockType,
    rotation: u8,
    flipped: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn arb_game_mode() -> impl Strategy<Value = GameMode> {
        prop_oneof![
            Just(GameMode::FullBoard),
            Just(GameMode::Ladder(LadderLevel::Level1)),
            Just(GameMode::Ladder(LadderLevel::Level2)),
            Just(GameMode::Ladder(LadderLevel::Level3)),
            Just(GameMode::Ladder(LadderLevel::Level4)),
            Just(GameMode::Ladder(LadderLevel::Level5)),
            Just(GameMode::FreePlay),
        ]
    }

    // Property 8: Block Area Conservation
    // 每种游戏配置的积木总面积等于活跃底盘面积
    // **Validates: Requirements 7.5**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_block_area_conservation(mode in arb_game_mode()) {
            let mut state = GameState::new();
            state.start_game(mode);

            let board_area = state.active_area();
            let block_area = state.tray_total_area();

            prop_assert_eq!(block_area, board_area,
                "Block total area ({}) must equal active board area ({})",
                block_area, board_area);
        }
    }

    // === Unit Tests ===
    // **Validates: Requirements 7.2, 7.3, 7.4, 9.1**

    #[test]
    fn test_fullboard_mode() {
        let mut state = GameState::new();
        state.start_game(GameMode::FullBoard);
        assert_eq!(state.phase, GamePhase::Playing);
        assert_eq!(state.board.rows, 6);
        assert_eq!(state.board.active_cols, 11);
        assert_eq!(state.tray_blocks.len(), 19);
    }

    #[test]
    fn test_ladder_level1() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level1));
        assert_eq!(state.board.active_cols, 4);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 4);
    }

    #[test]
    fn test_ladder_level2() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level2));
        assert_eq!(state.board.active_cols, 6);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 6);
    }

    #[test]
    fn test_ladder_level3() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level3));
        assert_eq!(state.board.active_cols, 9);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 9);
    }

    #[test]
    fn test_ladder_level4() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level4));
        assert_eq!(state.board.active_cols, 10);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 10);
    }

    #[test]
    fn test_ladder_level5() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level5));
        assert_eq!(state.board.active_cols, 11);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 11);
    }

    #[test]
    fn test_reset_clears_board_restores_tray() {
        let mut state = GameState::new();
        state.start_game(GameMode::FullBoard);
        let tray_count = state.tray_blocks.len();

        // Place a block
        let (id, block) = state.tray_blocks[0].clone();
        let origin = BoardPos { row: 0, col: 0 };
        if state.board.is_valid_placement(&block, origin) {
            state.board.try_place(id, &block, origin);
            state.tray_blocks.remove(0);
        }

        // Reset
        state.reset();
        assert_eq!(state.tray_blocks.len(), tray_count);
        assert!(!state.board.is_full());
        assert_eq!(state.phase, GamePhase::Playing);
    }

    // Property 9: Tray-Board Round-Trip
    // 放置后移除积木恢复托盘状态
    // **Validates: Requirements 8.2, 8.3**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_tray_board_round_trip(mode in arb_game_mode()) {
            let mut state = GameState::new();
            state.start_game(mode);

            // Skip FreePlay since it has no win condition but same blocks
            let tray_count_before = state.tray_blocks.len();
            if tray_count_before == 0 {
                return Ok(());
            }

            // Pick the first block from tray
            let (block_id, block) = state.tray_blocks[0].clone();

            // Try to place it at (0,0)
            let origin = BoardPos { row: 0, col: 0 };
            if state.board.is_valid_placement(&block, origin) {
                // Place block on board
                state.board.try_place(block_id, &block, origin);
                // Remove from tray
                state.tray_blocks.remove(0);

                prop_assert_eq!(state.tray_blocks.len(), tray_count_before - 1,
                    "Tray should have one fewer block after placement");

                // Now remove from board and return to tray
                let removed = state.board.remove_block(block_id);
                prop_assert!(removed.is_some(), "Should be able to remove placed block");

                let removed = removed.unwrap();
                state.tray_blocks.insert(0, (removed.block_id, removed.block));

                prop_assert_eq!(state.tray_blocks.len(), tray_count_before,
                    "Tray should be restored after round-trip");

                // Verify the board cells are empty again
                for &(dr, dc) in &block.cells {
                    let r = (origin.row as i8 + dr) as usize;
                    let c = (origin.col as i8 + dc) as usize;
                    prop_assert_eq!(state.board.grid[r][c], None,
                        "Cell ({},{}) should be empty after removal", r, c);
                }
            }
        }
    }
}
