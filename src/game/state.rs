// 游戏状态核心方法

use std::time::Instant;

use crate::block::{Block, BlockType};
use crate::board::Board;

use super::animation::WinAnimation;
use super::creative::CreativePattern;
use super::{GameMode, GamePhase, GameState, LadderLevel, Language, UndoAction};

impl GameState {
    /// 根据模式初始化游戏
    pub fn start_game(&mut self, mode: GameMode) {
        self.mode = mode;
        self.phase = GamePhase::Playing;
        self.dragging = None;
        self.selected_block = None;
        self.hint_highlight = None;
        self.hint_level = 0;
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
                // 2×A(3) + 2×B(4) + 2×C(4) + 2×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 2×H(4) + 1×I(2)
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
                // 2×A(3) + 2×B(4) + 2×C(4) + 2×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 2×H(4) + 1×I(2) + 1×J(5) + 1×Filler(1)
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
        let mode = self.mode;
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
        self.hint_level = 0;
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
        self.hint_level = 0;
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
            particles.push(super::animation::Particle {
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
            // 每 30 分钟（1800 秒）提醒休息
            let last = self.break_reminder_at.unwrap_or(0.0);
            if self.elapsed_secs - last >= 1800.0 && !self.show_break_reminder {
                self.show_break_reminder = true;
                self.break_reminder_at = Some(self.elapsed_secs);
            }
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
}
