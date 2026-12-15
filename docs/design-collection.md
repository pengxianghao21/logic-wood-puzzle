# 合辑架构设计（增量）

> 本文档为合辑级架构设计，覆盖 core/games/meta/ui 分层、GamePlugin、输入抽象、Meta 层、视觉系统、提示/难度系统。
> 铺块拼图单品架构见 `docs/design.md`（作为 §1，不变）。
> Meta 层详细设计见 `docs/meta-layer-spec.md`，视觉系统见 `docs/visual-system.md`——本文档不重复其内容，仅列架构要点并引用。

## §1 铺块拼图架构
→ 见 `docs/design.md`（单品架构，不在此重复）。

## §2 合辑分层架构

### 2.1 目录分层

```
src/
├── main.rs              # 入口：字体加载、game-picker、meta 接线
├── core/                # 游戏无关类型（跨游戏共享）
│   ├── kinds.rs         #   GameKind 枚举
│   ├── traits.rs        #   Game + GamePlugin trait
│   ├── hint.rs          #   HintProvider trait + HintResult
│   ├── difficulty.rs    #   DifficultyScorer trait + DifficultyScore
│   ├── progression.rs   #   Tier / HintLevel / CompletionReport / ProgressionSink
│   └── language.rs      #   Language enum
├── games/               # 每款游戏一个子模块 + 跨游戏测试
│   ├── mod.rs           #   模块根
│   ├── victory_integration_tests.rs # 跨游戏胜利条件集成测试
│   ├── tiling/          #   铺块拼图（block/board/solver/state/hint/input/i18n/persistence/creative/animation/difficulty）
│   ├── memory/          #   记忆翻牌（state）
│   └── sokoban/         #   推箱子（state/input/level/i18n/persistence）
├── meta/                # 跨游戏 Meta 层
│   ├── state.rs         #   MetaState（金币/星星/经验/等级/签到/地图/最佳记录）
│   ├── profile.rs       #   原子持久化档案 + 损坏隔离
│   ├── registry.rs      #   GamePlugin 注册表（game-picker 数据源）
│   ├── map.rs           #   区域渐进解锁世界地图
│   ├── regression.rs    #   经济回归测试
│   └── region_unlock_regression.rs # 区域解锁集成测试
├── sound.rs             # 音效（rodio 合成）
└── ui/
    ├── mod.rs           # iced app 框架、视图布局、工具栏、game-picker
    └── draw.rs          # Canvas 渲染（木质视觉系统、分层提示）
```

### 2.2 依赖方向
```
ui → games → core ← meta
                ↑
              meta 实现 ProgressionSink（core 定义 trait，meta 实现）
```
- `core` 不依赖 `games` / `meta` / `ui`（无循环）。
- `games` 依赖 `core`（用 trait），不依赖 `meta`（通过 `ProgressionSink` 抽象接入）。
- `meta` 依赖 `core`（实现 `ProgressionSink`）。
- `ui` 依赖 `games` + `meta` + `core`。

### 2.3 GamePlugin 注册表

```rust
pub trait GamePlugin: Send + Sync + Debug {
    fn id(&self) -> GameKind;
    fn display_name(&self) -> &'static str;
    fn level_list(&self) -> Vec<String>;
}

pub struct Registry { /* 已注册插件 */ }
impl Registry {
    pub fn register(&mut self, plugin: Box<dyn GamePlugin>);
    pub fn get(&self, kind: GameKind) -> Option<&dyn GamePlugin>;
    pub fn all(&self) -> impl Iterator<Item = &dyn GamePlugin>;
}
```
- `main.rs` 启动时注册 TilingPlugin / MemoryPlugin / SokobanPlugin。
- game-picker 从 `Registry::all()` 渲染游戏卡片。
- 新增游戏 = 新增 Plugin impl + 一行注册，不改 game-picker。

### 2.4 输入抽象（Game trait）

```rust
pub trait Game {
    type Message;
    type CanvasState: Default + Debug;
    fn handle_event(
        &self,
        canvas_state: &mut Self::CanvasState,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Self::Message>);
}
```
- 每款游戏解析自己的 canvas 事件为游戏消息。
- 拖拽（tiling）/ 点击（memory）/ 方向键 + 点击（sokoban）各自实现，不耦合到 `ui/mod.rs`。
- `&self`（非 `&mut self`）因 iced `canvas::Program::update` 仅提供 `&self`；游戏返回消息，UI update 循环应用变更。

### 2.5 GameKind 枚举

```rust
pub enum GameKind { Tiling, Memory, Sudoku, Sokoban }
```
- `Sudoku` 为前向声明（未实现），UI 标注"规划中"。
- 用于 Registry 查找 + Meta 层 LevelKey 命名空间。

## §3 Meta 层设计
→ 完整 spec 见 `docs/meta-layer-spec.md`。本节列架构要点。

### 3.1 ProgressionSink 单一入口
```rust
pub trait ProgressionSink {
    fn complete_level(&mut self, report: CompletionReport) -> MetaDelta;
}
```
- 所有游戏通过此单一入口接入 Meta 层（取代旧的 `record_completion` 双写）。
- `CompletionReport`：`level_key` / `elapsed_secs` / `hint_count` / `hint_max: Option<HintLevel>` / `tier`。
- `MetaDelta`：`coins_earned` / `exp_gained` / `new_stars` / `prev_stars` / `leveled_up` / `unlocked_region_ids`。
- `MetaState`（meta/state.rs）实现此 trait。

### 3.2 纯逻辑函数（core/progression.rs）
游戏无关、无状态、可单测：
- `star_from_hint_max(Option<HintLevel>) -> u8`
- `tier_multiplier(Tier) -> f64`
- `hint_cost(HintLevel, Tier) -> Option<u32>`（None = 禁用）
- `resolve_hint(requested, tier, coins) -> Option<HintLevel>`（降级逻辑）
- `deadlock_threshold(Tier) -> Option<f64>`（行为死锁 nudge 阈值）

### 3.3 LevelKey
- 当前版本复用各游戏已有 `mode_key()` 字符串（`"full"` / `"ladder_Level1"` / `"beginner"` …）作为单一命名空间。
- 避免迁移，不破坏现有 `best_times.json`。
- 未来可统一为 `"game:mode:level"` 格式（新 map，无需迁移）。

### 3.4 档案持久化
- `profile.json` 独立保存（不随 SaveData 删除）。
- `version: u32`，所有字段 `#[serde(default)]`，无迁移框架。
- 字段 add-only；语义变更 bump version + 新字段。

### 3.5 区域解锁
- `WorldMap` = 智慧森林 3 区域（萌芽林 / 匠人谷 / 大师峰）。
- `Region.unlock: UnlockReq`（`Level(u32)` | `Stars{region, count}` | `And(...)`）。
- `complete_level` 末尾调 `check_region_unlocks(level, stars)`。
- 当前版本仅区域 1 填充关卡，2/3 占位。

## §4 视觉系统设计
→ 完整 spec 见 `docs/visual-system.md`。本节列架构要点。

### 4.1 木质材质系统
- 单一光源（左上 315°），凸起左上高光 / 右下阴影，凹陷相反。
- 木纹渐变色标（WOOD_LIGHT / WOOD_MID / WOOD_DARK / WOOD_RECESS / GRAIN_WARM / GRAIN_DARK / KNOT）。
- Bevel 规则：凸起 / 凹陷不同斜面方向。
- 投影：硬偏移 + alpha（iced canvas 无高斯模糊）。

### 4.2 色盲安全纹理签名（TextureSig）
- 每种积木类型有独立纹理签名（grain 方向 + 节点数 + 边角刻痕）。
- deuteranopia/protanopia 下不靠色相区分。
- `draw_wood_cell` 按 `BlockType` 绘制对应纹理路径。

### 4.3 五维能力双编码
- 观察 / 记忆 / 空间 / 逻辑 / 动觉 → 颜色 + 形状双编码。
- 颜色复用积木色族，保证调色板自洽。

### 4.4 字体尺度
- Display 38 / H1 28 / H2 22 / Body-large 18（萌新档最小）/ Body 15 / Caption 13 / Micro 12。
- WCAG AA 对比度全达标。CJK + Latin 双栈，运行时按平台选。

### 4.5 三阶段胜利动画
- 0-200ms：暖色 overlay 淡入。
- 200-500ms：木屑 / 光点粒子飘散。
- 500-600ms：角落木质生灵剪影睁眼。

## §5 提示 / 难度系统设计

### 5.1 HintProvider trait（core/hint.rs）

```rust
pub trait HintProvider {
    type State;
    type Highlight;
    type Direction;
    type ExactMove;
    fn key_decision_points(&self, state: &Self::State) -> HintResult<Vec<Self::Highlight>>; // L1
    fn direction_hint(&self, state: &Self::State) -> HintResult<Self::Direction>;            // L2
    fn exact_hint(&self, state: &Self::State) -> HintResult<Self::ExactMove>;                // L3
    fn full_solution(&self, state: &Self::State) -> HintResult<Vec<Self::ExactMove>>;        // L4
}
```
- 关联类型让每款游戏用自己的 State / 输出类型，trait 保持游戏无关。
- `HintResult<T>` = `Ok(T) | DeadEnd`（死局检测）。
- UI 层在调用前先经 `resolve_hint` / `charge_hint`（progression.rs）处理档位 / 代价，trait 只算提示。

### 5.2 DifficultyScorer trait（core/difficulty.rs）

```rust
pub trait DifficultyScorer {
    type Level;
    fn score(&self, level: &Self::Level) -> DifficultyScore;
}
```
- 离线评分（关卡生成时），结果序列化随关卡数据。运行时只读。
- `DifficultyScore { scalar: f32 (0-1), tier_hint: Tier, diagnostics: Vec<(Cow, f32)> }`。
- `tier_from_scalar`：< 0.40 萌新 / < 0.70 匠人 / ≥ 0.70 大师。

### 5.3 提示 / 代价 / 星级的关系
```
玩家请求 HintLevel
    ↓
resolve_hint(requested, tier, coins) → 实际触发的 HintLevel（降级后）
    ↓
charge_hint 扣金币
    ↓
HintProvider::xxx_hint(state) → HintResult
    ↓
记录 hint_count / hint_max
    ↓
complete_level 时 star_from_hint_max(hint_max) → 星级
```

### 5.4 测试覆盖（已落地）
- `core/progression.rs`：36 组合矩阵（3 档位 × 4 提示级 × 3 余额态），覆盖扣费 / 降级 / 禁用 / 反匮乏。
- `meta/regression.rs`：经济回归（首通 / 升星 / 重玩 / L4 / 旧存档 / 时钟回拨 / 原子写入与损坏隔离）。
- `meta/region_unlock_regression.rs`：区域解锁集成测试。
- `games/victory_integration_tests.rs`：跨游戏胜利条件集成测试（铺块 / 记忆翻牌 / 推箱子）。
- `ui/mod.rs` & `ui/draw.rs`：UI 集成测试（记忆翻牌 16ms 计时与响应式命中、档位提示经济、创意完成、启动签到、暗木主题、推箱子通关与死锁绘制）。
- 总测试数 **315**（`cargo test`，0 失败、0 警告）+ release 求解性能预算测试 `perf_under_100ms_release`。
