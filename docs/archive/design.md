# 设计文档：Logic Wood Puzzle 桌面拼图游戏

> **历史基线说明**：本文档为 v0.1 铺块拼图单品架构设计（保留作为合辑 §1 参考）。文中 **Liquid Glass 渲染**、旧版平面目录（`src/block.rs` / `src/board.rs` / `src/game/*` / `src/ui/event.rs`）、单品 `GameState`/`Message` 定义与早期测试计数均已被合辑分层架构（`src/{core,games,meta,ui}`）、木质视觉系统与模块契约取代——最新架构请以 `docs/design-collection.md`、`docs/visual-system.md`、`README.md` 及 `src/**/README.md` 为准。

## 概述

本设计文档描述一款基于 Rust + iced GUI 框架的桌面拼图游戏。游戏核心是一个 6×11 网格底盘（19 块积木总面积 66 格），玩家通过拖拽、旋转、翻转 19 块不同形状的彩色积木来填满底盘。

技术选型：

- 语言：Rust
- GUI 框架：iced 0.13（Elm 架构 Rust GUI 框架，支持 Canvas 自定义绘制）
- 音频：rodio 0.19（程序合成正弦波音效，无需外部音频文件）
- 渲染：iced 内置的 `canvas` widget 用于绘制网格、积木和 Liquid Glass 风格 UI
- 架构模式：Elm Architecture（Model-View-Update），与 iced 框架天然契合
- 测试：proptest（属性测试）
- 中文字体：运行时加载系统 CJK 字体（macOS: PingFang SC, Windows: Microsoft YaHei, Linux: Noto Sans CJK SC）
- 多语言：类型安全的 I18nKey enum（编译期检查，替代字符串 key）

## 架构

采用 iced 框架的 Elm 架构（Model-View-Update）：

```text
┌──────────────────────────────────────────────────┐
│                  Application                      │
│  ┌─────────┐  ┌──────────┐  ┌────────────────┐  │
│  │  Model   │  │  Update  │  │     View       │  │
│  │(GameState)│  │(Message) │  │ (Canvas/Widgets)│  │
│  └─────────┘  └──────────┘  └────────────────┘  │
│       │             │              │              │
│  ┌────┴─────────────┴──────────────┴──────┐      │
│  │            Core Logic Layer             │      │
│  │  ┌────────┐ ┌──────────┐ ┌──────────┐  │      │
│  │  │ Board  │ │  Block   │ │ Solver   │  │      │
│  │  │Manager │ │Transform │ │(Bitmask) │  │      │
│  │  └────────┘ └──────────┘ └──────────┘  │      │
│  │  ┌────────┐ ┌──────────┐               │      │
│  │  │ Sound  │ │  I18n    │               │      │
│  │  │(rodio) │ │(中/英)   │               │      │
│  │  └────────┘ └──────────┘               │      │
│  └────────────────────────────────────────┘      │
└──────────────────────────────────────────────────┘
```

### 模块划分

| 模块 | 职责 | 文件 |
| --- | --- | --- |
| `main.rs` | 应用入口，iced Application 启动，CJK 字体加载，教程检查 | `src/main.rs` |
| `block` | 积木形状定义、旋转翻转变换、颜色映射 | `src/block.rs` |
| `board` | 底盘网格管理、放置验证、胜利检测 | `src/board.rs` |
| `solver` | 回溯求解算法（u128 位图优化、预计算放置方案、最受约束优先） | `src/solver.rs` |
| `game` | 游戏状态结构体、枚举定义（GameMode, GamePhase, TutorialStep） | `src/game/mod.rs` |
| `game::state` | 核心方法（开始游戏、撤销/重做、计时器、提示、粒子动画） | `src/game/state.rs` |
| `game::i18n` | 类型安全的多语言支持（I18nKey enum，中英文） | `src/game/i18n.rs` |
| `game::persistence` | 存档/读档、最佳成绩持久化（JSON） | `src/game/persistence.rs` |
| `game::creative` | 创意模式图案定义（机器人、小花、火箭、爱心、小屋） | `src/game/creative.rs` |
| `game::animation` | 动画/拖拽状态类型（粒子、撤销动作、提示高亮） | `src/game/animation.rs` |
| `sound` | 音效反馈（rodio 程序合成正弦波：放置、错误、胜利） | `src/sound.rs` |
| `ui` | iced View 层入口，视图布局、Canvas Program、消息定义 | `src/ui/mod.rs` |
| `ui::draw` | Canvas 绘制（Liquid Glass 风格背景、底盘、积木、分层提示、托盘） | `src/ui/draw.rs` |
| `ui::event` | Canvas 事件处理（鼠标拖拽、键盘快捷键、碰撞检测） | `src/ui/event.rs` |

## 组件与接口

### Block 模块

```rust
type CellOffset = (i8, i8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum BlockType {
    A, B, C, D, E, F, G, H, I, J, Filler,
}

#[derive(Clone, Debug)]
struct Block {
    block_type: BlockType,
    cells: Vec<CellOffset>,
    rotation: u8,    // 0, 1, 2, 3 (×90°)
    flipped: bool,
}

impl Block {
    fn new(block_type: BlockType) -> Self;
    fn base_shape(block_type: BlockType) -> Vec<CellOffset>;
    fn rotate_cw(&mut self);          // (r, c) → (c, -r) + normalize
    fn flip_horizontal(&mut self);    // (r, c) → (r, -c) + normalize
    fn apply_transform(&mut self);
    fn normalize(cells: &mut Vec<CellOffset>);
    fn color(block_type: BlockType) -> Color;
    fn create_inventory() -> Vec<Block>;  // 19 blocks, 66 total cells
    fn sorted_cells(&self) -> Vec<CellOffset>;
}
```

### Board 模块

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct BoardPos { row: usize, col: usize }

#[derive(Clone, Debug)]
struct PlacedBlock {
    block_id: usize,
    block: Block,
    origin: BoardPos,
}

struct Board {
    rows: usize,            // 固定 = 6
    cols: usize,            // 固定 = 12（内部数组宽度）
    active_cols: usize,     // 当前活跃列数（由模式/Divider 控制）
    grid: [[Option<usize>; 12]; 6],
    placed_blocks: Vec<PlacedBlock>,
}

impl Board {
    fn new(active_cols: usize) -> Self;
    fn try_place(&mut self, block_id: usize, block: &Block, origin: BoardPos) -> bool;
    fn is_valid_placement(&self, block: &Block, origin: BoardPos) -> bool;
    fn remove_block(&mut self, block_id: usize) -> Option<PlacedBlock>;
    fn is_full(&self) -> bool;
    fn empty_cells(&self) -> Vec<BoardPos>;
    fn clear(&mut self);
}
```

### Solver 模块（位图优化）

```rust
struct Solver;

impl Solver {
    fn solve(board: &Board, remaining_blocks: &[(usize, Block)]) -> Option<Vec<(usize, BoardPos, Block)>>;
    fn hint(board: &Board, remaining_blocks: &[(usize, Block)]) -> Option<(usize, BoardPos, Block)>;
}

// 内部实现：
// - u128 位图表示底盘状态（每 bit 对应一个格子）
// - 预计算所有积木在所有位置的放置掩码
// - 最受约束优先排序（优先填充空格最少的区域）
// - 回溯搜索 + 剪枝
```

### Game 模块

```rust
enum GameMode { FullBoard, Ladder(LadderLevel), FreePlay }  // derives Copy
enum LadderLevel { Level1, Level2, Level3, Level4, Level5 }  // derives Copy
enum GamePhase { ModeSelection, Tutorial(TutorialStep), Playing, Won }
enum TutorialStep { Welcome, Rotate, Remove, Hint, Ready }
enum Language { Chinese, English }

struct DragState {
    block_id: usize,
    block: Block,
    cursor_pos: (f32, f32),
    snap_pos: Option<BoardPos>,
    from_board: bool,
    tray_index: Option<usize>,
}

struct HintHighlight { block_id: usize, block: Block, origin: BoardPos }
struct SolutionAnimation { steps: Vec<(usize, BoardPos, Block)>, current_step: usize }

enum UndoAction {
    Place { block_id, block, origin, tray_index },
    Remove { block_id, block, origin },
}

struct GameState {
    phase: GamePhase,
    mode: GameMode,
    board: Board,
    tray_blocks: Vec<(usize, Block)>,
    dragging: Option<DragState>,
    selected_block: Option<usize>,
    hint_highlight: Option<HintHighlight>,
    hint_level: u8,                      // 分层提示级别 (0=无, 1=区域, 2=类型, 3=位置)
    solution_anim: Option<SolutionAnimation>,
    status_message: Option<String>,
    undo_stack: Vec<UndoAction>,
    redo_stack: Vec<UndoAction>,
    start_time: Option<Instant>,
    elapsed_secs: f64,
    best_times: HashMap<String, f64>,
    language: Language,
    cjk_available: bool,
    sound_enabled: bool,
    hint_count: u32,
    attempt_count: u32,
    show_help: bool,
    creative_pattern: Option<CreativePattern>,
    place_anim: Option<PlaceAnimation>,
    win_anim: Option<WinAnimation>,
    break_reminder_at: Option<f64>,      // 上次休息提醒时的已用秒数
    show_break_reminder: bool,           // 是否显示休息提醒弹窗
}
```

### Sound 模块

```rust
enum SoundEffect { Place, Error, Win }

fn play(effect: SoundEffect);
// 在后台线程播放，非阻塞
// 使用 rodio OutputStream + Sink
// 正弦波合成：SineWave struct 实现 rodio::Source
// Place: C5→E5 上升音
// Error: 200Hz→150Hz 低沉双音
// Win: C5→E5→G5→C6 琶音
```

### UI 模块（iced View 层）

```rust
enum Message {
    SelectMode(GameMode),
    StartDrag(usize), DragMove(f32, f32), EndDrag,
    RotateBlock, FlipBlock,
    RotateHovered(usize), FlipHovered(usize),
    ReturnBlockToTray(usize),
    Reset, NewGame, RequestHint, RequestSolution,
    NextLevel, PickUpBlock(usize),
    InvalidFlashTick, SolutionAnimTick,
    Tick,                                // 统一的计时/动画 tick（替代 AnimTick + TimerTick）
    Undo, Redo,
    ToggleLanguage, ToggleSound, ToggleHelp,
    SaveGame, LoadGame,
    SelectCreativePattern(CreativePattern),
    ShowPatternSelect, BackFromPatternSelect,
    ToggleSettings,                      // 展开/收起设置面板
    DismissBreakReminder,                // 关闭休息提醒
    TutorialNext, TutorialSkip,          // 教程导航
}
```

### UI::Draw 子模块

Canvas 绘制函数，Liquid Glass 风格：

- `draw_glass_background()` — 渐变背景
- `draw_glass_panel()` — 毛玻璃面板（半透明白 + 圆角 + 阴影）
- `draw_board_cells()` — 底盘格子（空格 + 已放置积木 + 3D 斜面效果）
- `draw_grid_lines()` — 网格线
- `draw_invalid_flash()` — 无效放置红色闪烁
- `draw_hint_highlight()` — 提示高亮（绿色边框）
- `draw_drag_preview()` — 拖拽预览（带投影）
- `draw_tray()` — 托盘区域（3 列布局）

### UI::Event 子模块

Canvas 事件处理：

- `handle_event()` — 主事件分发
- `hit_test_tray_block()` — 托盘积木点击检测
- `hit_test_board_block()` — 底盘积木点击检测
- 鼠标事件：左键拖拽/拾取、右键移除、移动跟踪、释放放置
- 键盘事件：R 旋转、F 翻转、H 帮助、Ctrl+Z 撤销、Ctrl+Shift+Z 重做

## 数据模型

### 积木形状定义

每种积木类型的基础形状用 `(row, col)` 偏移量列表表示，以左上角为原点 `(0, 0)`：

| 类型 | 形状 | 偏移量 | 面积 |
| --- | --- | --- | --- |
| A (I-3) | `■■■` | `[(0,0), (0,1), (0,2)]` | 3 |
| B (I-4) | `■■■■` | `[(0,0), (0,1), (0,2), (0,3)]` | 4 |
| C (O) | 2×2 方块 | `[(0,0), (0,1), (1,0), (1,1)]` | 4 |
| D (小L) | L型 3格 | `[(0,0), (0,1), (1,0)]` | 3 |
| E (大L) | L型 4格 | `[(0,0), (1,0), (2,0), (2,1)]` | 4 |
| F (T) | T型 4格 | `[(0,0), (0,1), (0,2), (1,1)]` | 4 |
| G (Z) | Z型 4格 | `[(0,0), (0,1), (1,1), (1,2)]` | 4 |
| H (小凸) | 凸型 4格 | `[(0,1), (1,0), (1,1), (1,2)]` | 4 |
| I (I-2) | `■■` | `[(0,0), (0,1)]` | 2 |
| J (U) | U型 5格 | `[(0,0), (0,2), (1,0), (1,1), (1,2)]` | 5 |
| Filler | `■` | `[(0,0)]` | 1 |

积木数量配置：A×2, B×2, C×2, D×4, E×2, F×1, G×1, H×2, I×1, J×1, Filler×1 = 19 块，总面积 = 66 格

### 几何变换数学

- 顺时针旋转 90°: `(r, c) → (c, -r)` 然后归一化
- 水平翻转: `(r, c) → (r, -c)` 然后归一化
- 归一化: 将所有偏移量平移使最小 row 和 col 为 0

### 颜色映射

| 类型 | 颜色 | RGB |
| --- | --- | --- |
| A | 红色 | (0.85, 0.25, 0.25) |
| B | 橙色 | (0.90, 0.55, 0.20) |
| C | 黄色 | (0.90, 0.80, 0.30) |
| D | 绿色 | (0.40, 0.75, 0.40) |
| E | 青色 | (0.30, 0.75, 0.75) |
| F | 蓝色 | (0.30, 0.45, 0.80) |
| G | 紫色 | (0.60, 0.35, 0.75) |
| H | 粉色 | (0.90, 0.55, 0.70) |
| I | 原木色 | (0.75, 0.60, 0.40) |
| J | 深蓝 | (0.15, 0.25, 0.55) |
| Filler | 白色 | (0.90, 0.90, 0.88) |

### 阶梯闯关积木子集

| 关卡 | 区域 | 面积 | 积木组合 |
| --- | --- | --- | --- |
| Level 1 | 6×4 | 24 | 2×C(4) + 4×D(3) + 1×B(4) = 8+12+4 = 24 |
| Level 2 | 6×6 | 36 | 2×A(3) + 2×C(4) + 2×E(4) + 1×F(4) + 1×G(4) + 1×J(5) + 1×Filler(1) = 36 |
| Level 3 | 6×9 | 54 | 2×A(3) + 2×B(4) + 2×C(4) + 2×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 2×H(4) + 1×I(2) = 54 |
| Level 4 | 6×10 | 60 | 2×A(3) + 2×B(4) + 2×C(4) + 2×D(3) + 2×E(4) + 1×F(4) + 1×G(4) + 2×H(4) + 1×I(2) + 1×J(5) + 1×Filler(1) = 60 |
| Level 5 | 6×11 | 66 | 全部 19 块（同全盘挑战） |

### 求解器算法（位图优化）

采用 u128 位图 + 预计算 + 回溯搜索：

1. 将 6×11 底盘映射为 u128 位图（每 bit 对应一个格子）
2. 预计算所有积木在所有位置的放置掩码（PlacementMask）
3. 找到底盘上第一个空格（trailing zeros）
4. 按最受约束优先排序（能放置位置最少的积木优先尝试）
5. 遍历剩余积木的所有预计算放置方案，用位运算检查冲突
6. 如果放置合法（mask & board == 0），递归求解剩余部分
7. 如果递归失败，回溯并尝试下一个积木/变换

### 持久化

- 游戏存档：JSON 格式，保存到 `dirs::data_dir()/logic-wood-puzzle/save.json`
- 最佳成绩：JSON 格式，保存到 `dirs::data_dir()/logic-wood-puzzle/best_times.json`
- 退出时自动保存当前游戏状态，主菜单提供"继续游戏"按钮
- 存档数据包含：模式、底盘配置、已放置积木（类型/旋转/翻转/位置）、托盘积木、已用时间、语言

### UI 渲染特性

#### Liquid Glass 风格

- 渐变背景：浅灰蓝 (0.92, 0.93, 0.96) → 暖灰 (0.85, 0.86, 0.90)
- 毛玻璃面板：半透明白 (1.0, 1.0, 1.0, 0.55) + 白色边框 (alpha=0.7) + 圆角 12px + 阴影
- 空格子：极浅灰 (0.96, 0.96, 0.97, 0.6)

#### 积木 3D 效果

- 每个积木单元格绘制主体颜色后叠加：
  - 左上高光边 (白色 alpha=0.25) 模拟光照
  - 右下阴影边 (黑色 alpha=0.2) 模拟深度

#### 托盘多列布局

- 托盘区域分为 3 列，每列宽 120px
- 积木按顺序分配到各列，从上到下排列
- 单元格大小 22px（小于底盘的 45px）

#### 拖拽吸附

- 拖拽时计算积木包围盒中心偏移，使吸附位置与视觉拖拽位置对齐
- 拖拽预览带 3px 偏移投影
- 取消拖拽时积木插回托盘原始位置（通过 DragState.tray_index 记录）

#### 胜利界面

- 胜利后不跳转到独立界面，而是在完成的拼图上方叠加祝贺文字和按钮
- 玩家可以欣赏完成的拼图效果

### CJK 字体加载

- 运行时按优先级尝试加载系统字体：
  - macOS: PingFang.ttc → STHeiti Light.ttc → Hiragino Sans GB.ttc
  - Windows: msyh.ttc → simsun.ttc → simhei.ttf
  - Linux: Noto Sans CJK SC
- 使用 `Box::leak` 将字体数据转为 `'static` 生命周期
- 无 CJK 字体时自动切换英文界面（`cjk_available` 标志）

### 音效系统

- 基于 rodio 0.19，程序合成正弦波，无需外部音频文件
- 三种音效：
  - Place（放置成功）：C5→E5 短促上升音
  - Error（放置失败）：200Hz→150Hz 低沉双音
  - Win（胜利）：C5→E5→G5→C6 上升琶音
- 后台线程播放，非阻塞
- 线性淡出避免爆音
- 可通过 UI 按钮开关音效

## 正确性属性

### Property 1: 变换往返一致性（Transform Round-Trip）

*For any* block shape, applying 4 consecutive clockwise 90° rotations SHALL produce a set of cell offsets identical to the original. Similarly, *for any* block shape, applying 2 consecutive horizontal flips SHALL produce a set of cell offsets identical to the original.

Validates: Requirements 2.4, 2.5

### Property 2: 旋转变换数学正确性（Rotation Transform Correctness）

*For any* set of cell offsets, applying a clockwise 90° rotation SHALL transform each offset `(r, c)` to `(c, -r)` followed by normalization.

Validates: Requirements 2.6

### Property 3: 像素坐标到网格吸附（Pixel-to-Grid Snapping）

*For any* pixel coordinate `(px, py)` within the board rendering area, the snap-to-grid function SHALL return the grid position `(row, col)` such that `row = floor(py / cell_size)` and `col = floor(px / cell_size)`, clamped to valid board bounds.

Validates: Requirements 3.2

### Property 4: 有效放置更新底盘（Valid Placement Updates Board）

*For any* block and *any* valid board position, after calling `try_place`, every cell offset of the block relative to the origin SHALL be marked as occupied in the board grid with the block's ID.

Validates: Requirements 3.3

### Property 5: 无效放置保持状态不变（Invalid Placement Preserves State）

*For any* block and *any* board position where `is_valid_placement` returns false, attempting `try_place` SHALL leave the board grid state completely unchanged.

Validates: Requirements 3.4

### Property 6: 放置验证正确性（Placement Validation Correctness）

*For any* block, *any* board state, and *any* origin position, `is_valid_placement` SHALL return true if and only if: (a) every cell falls within the active board boundaries, AND (b) no cell overlaps with any already-occupied cell.

Validates: Requirements 5.1, 5.2

### Property 7: 胜利检测正确性（Win Detection Correctness）

*For any* board state, `is_full` SHALL return true if and only if every cell in the active area is occupied.

Validates: Requirements 6.1

### Property 8: 积木面积守恒（Block Area Conservation）

*For any* valid game configuration (mode + level), the sum of cell counts of all provided blocks SHALL equal the number of cells in the active board area.

Validates: Requirements 7.5

### Property 9: 托盘-底盘往返一致性（Tray-Board Round-Trip）

*For any* block successfully placed on the board from the tray, removing that block and returning it to the tray SHALL restore the tray count, and the board cells previously occupied SHALL be empty.

Validates: Requirements 8.2, 8.3

### Property 10: 提示有效性（Hint Validity）

*For any* solvable board state, the hint returned by the Solver SHALL be a valid placement that passes `is_valid_placement`.

Validates: Requirements 10.1

### Property 11: 求解完整性（Solution Completeness）

*For any* solvable board state, the complete solution returned by the Solver SHALL result in a board where `is_full` returns true, with no overlapping blocks.

Validates: Requirements 10.2

## 错误处理

| 场景 | 处理方式 |
| --- | --- |
| 积木放置越界/重叠 | 拒绝放置，积木返回托盘原位，红色闪烁动画提示，播放错误音效 |
| 悬停旋转/翻转后放不下 | 自动还原变换，积木保持原状 |
| 求解器无解 | 显示状态消息"当前布局无法完成，请尝试调整已放置的积木" |
| 窗口大小过小 | 设置最小窗口尺寸 800×600 |
| CJK 字体加载失败 | 自动切换英文界面 |
| 音频设备不可用 | 静默失败，不影响游戏 |

## 测试策略

### 单元测试

- 每种积木类型的基础形状正确性（10 种类型 + 1 补位）
- 每种积木类型的颜色映射正确性
- 积木总数为 19，总面积为 66
- 各游戏模式的初始化配置（FullBoard: 6×11/19块, Ladder Level1-5）
- 重置功能：底盘清空、托盘恢复
- 求解器对已知可解/不可解配置的正确性
- 求解器变换去重（方块 1 种、短条 2 种、单格 1 种）

### 属性测试

使用 `proptest` 库，每个属性至少 100 次迭代：

- Property 1: Transform Round-Trip
- Property 2: Rotation Transform Correctness
- Property 3: Pixel-to-Grid Snapping (200 次迭代)
- Property 4: Valid Placement Updates Board (200 次迭代)
- Property 5: Invalid Placement Preserves State (200 次迭代)
- Property 6: Placement Validation Correctness (200 次迭代)
- Property 7: Win Detection Correctness
- Property 8: Block Area Conservation
- Property 9: Tray-Board Round-Trip
- Property 10: Hint Validity
- Property 11: Solution Completeness

### 测试框架

- 单元测试：Rust 内置 `#[cfg(test)]` 模块
- 属性测试：`proptest` crate
- 当前测试数量：29 个（16 单元测试 + 13 属性测试）
