// 动画和拖拽状态

use super::block::{Block, BlockType};
use super::board::{BoardPos, PlacedBlock};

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
    /// 重置底盘前快照（支持一键撤销误重置，P5）
    Reset {
        before_placed: Vec<PlacedBlock>,
        before_tray: Vec<(usize, Block)>,
        after_tray: Vec<(usize, Block)>,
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

// === Win feedback animation (spec §13: 600ms three-phase) ===

/// Total win-feedback duration in frames (600ms @ 60fps tick).
pub const WIN_TOTAL_FRAMES: u32 = 36;
/// End of the Breathe phase (exclusive); 0–200ms.
pub const BREATHE_END: u32 = 12;
/// End of the Particles phase (exclusive); 200–500ms.
pub const PARTICLE_END: u32 = 30;
// Awaken phase: PARTICLE_END..WIN_TOTAL_FRAMES (500–600ms).

/// Win-feedback phase, derived from the elapsed frame counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinPhase {
    /// 0–200ms: warm breathing overlay over the board.
    Breathe,
    /// 200–500ms: wood-shaving + sparkle particles burst from the centre.
    Particles,
    /// 500–600ms: corner creature silhouettes awaken (eyes fade in + blink).
    Awaken,
}

/// Particle kind for the win burst (spec §13.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleKind {
    /// Wood shaving: small rotating rectangle, warm brown.
    WoodShaving,
    /// Sparkle: small gold dot.
    Sparkle,
}

/// A single win-feedback particle.
#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub color: iced::Color,
    pub life: f32, // 0.0 ~ 1.0
    pub kind: ParticleKind,
    pub rotation: f32, // current angle (radians), used by WoodShaving
    pub spin: f32,     // rotation per tick (radians), used by WoodShaving
}

/// 600ms three-phase win animation state (spec §13).
#[derive(Clone, Debug)]
pub struct WinAnimation {
    pub particles: Vec<Particle>,
    /// Elapsed frames since the win triggered.
    pub frame: u32,
}

/// Life decay per tick during the Particles phase.
const PARTICLE_LIFE_DECAY: f32 = 1.0 / (PARTICLE_END - BREATHE_END) as f32;

impl WinAnimation {
    /// Current phase derived from the frame counter.
    pub fn phase(&self) -> WinPhase {
        if self.frame < BREATHE_END {
            WinPhase::Breathe
        } else if self.frame < PARTICLE_END {
            WinPhase::Particles
        } else {
            WinPhase::Awaken
        }
    }

    /// Whether the full 600ms sequence has elapsed.
    pub fn is_finished(&self) -> bool {
        self.frame >= WIN_TOTAL_FRAMES
    }

    /// Advance one frame. Particles only move/decay during the Particles phase
    /// so they sit dormant (unrendered) over the Breathe overlay and are gone
    /// before the Awaken phase.
    pub fn tick(&mut self) {
        if self.phase() == WinPhase::Particles {
            for p in &mut self.particles {
                p.x += p.vx;
                p.y += p.vy;
                // Heavier gravity on wood shavings (they tumble), lighter on sparks.
                p.vy += if p.kind == ParticleKind::WoodShaving {
                    0.05
                } else {
                    0.03
                };
                p.rotation += p.spin;
                p.life -= PARTICLE_LIFE_DECAY;
            }
            self.particles.retain(|p| p.life > 0.0);
        }
        self.frame = self.frame.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn particle(kind: ParticleKind) -> Particle {
        Particle {
            x: 0.0,
            y: 0.0,
            vx: 1.0,
            vy: -1.0,
            color: iced::Color::WHITE,
            life: 1.0,
            kind,
            rotation: 0.0,
            spin: 0.1,
        }
    }

    #[test]
    fn phase_transitions_at_correct_frames() {
        let mut anim = WinAnimation {
            particles: Vec::new(),
            frame: 0,
        };
        // Breathe: frames 0..=11.
        assert_eq!(anim.phase(), WinPhase::Breathe);
        for _ in 0..11 {
            anim.tick();
        }
        assert_eq!(anim.frame, 11);
        assert_eq!(anim.phase(), WinPhase::Breathe);
        anim.tick(); // frame 12
        assert_eq!(anim.phase(), WinPhase::Particles);
        // Particles: frames 12..=29.
        for _ in 0..17 {
            anim.tick();
        }
        assert_eq!(anim.frame, 29);
        assert_eq!(anim.phase(), WinPhase::Particles);
        anim.tick(); // frame 30
        assert_eq!(anim.phase(), WinPhase::Awaken);
        // Awaken: frames 30..=35, finished at 36.
        assert!(!anim.is_finished());
        for _ in 0..5 {
            anim.tick();
        }
        assert_eq!(anim.frame, 35);
        assert!(!anim.is_finished());
        anim.tick(); // frame 36
        assert!(anim.is_finished());
    }

    #[test]
    fn particles_decay_only_during_particles_phase() {
        let mut anim = WinAnimation {
            particles: vec![particle(ParticleKind::WoodShaving), particle(ParticleKind::Sparkle)],
            frame: 0,
        };
        // Breathe phase: particles neither move nor decay.
        for _ in 0..12 {
            anim.tick();
        }
        assert_eq!(anim.particles.len(), 2);
        assert!((anim.particles[0].life - 1.0).abs() < 1e-6);
        assert!(anim.particles[0].x.abs() < 1e-6);

        // First Particles tick: movement + decay begin.
        let prev_y = anim.particles[0].y;
        anim.tick();
        assert_ne!(anim.particles[0].y, prev_y, "particle should move");
        assert!(anim.particles[0].life < 1.0, "life should decay");

        // Remaining 17 particle ticks drain life to 0 and remove both.
        for _ in 0..17 {
            anim.tick();
        }
        assert!(anim.particles.is_empty(), "particles gone by end of Particles phase");
    }

    #[test]
    fn wood_shaving_rotation_advances() {
        let mut anim = WinAnimation {
            particles: vec![particle(ParticleKind::WoodShaving)],
            frame: BREATHE_END, // start inside the Particles phase
        };
        let r0 = anim.particles[0].rotation;
        anim.tick();
        assert!((anim.particles[0].rotation - (r0 + 0.1)).abs() < 1e-6);
    }
}
