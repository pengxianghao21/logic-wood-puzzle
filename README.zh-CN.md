# 益智木质拼图 Logic Wood Puzzle

[English](README.md) | 简体中文

## 系统概览

基于 Rust + [iced](https://github.com/iced-rs/iced) 0.13 构建的桌面拼图游戏**合集**。三款可玩游戏 —— 铺块拼图、记忆翻牌、推箱子 —— 共享同一套手绘木质视觉系统、统一的跨游戏 Meta 进度层（`ProgressionSink`：金币 / 星星 / 经验与等级 / 每日签到 / 难度档位经济）以及分档位提示支持。可在合集主菜单直接切换游戏与难度档位。

运行时，crate 入口（`src/main.rs`）探测并加载系统 CJK 字体（将识别到的字体族同步至 `src/ui`）、启用 `iced::Theme::Dark`、将三款游戏插件注册到 `MetaState`、在 GUI 启动时执行每日签到，并以 Elm 架构（`update` / `view` / `subscription`）启动 `PuzzleApp`（`src/ui`）。`PuzzleApp` 通过 `crate::core::Game` 分发铺块与推箱子的画布/键盘交互（记忆翻牌点击由 `src/ui/mod.rs` 配合 `draw::compute_memory_grid_layout` 直接处理），将跨游戏进度与原子 JSON 持久化委托给 `src/meta`，将铺块回溯求解卸载到 Tokio 阻塞线程池（带可取消令牌），并通过单个懒启动常驻音频线程合成 `rodio` 音效（`src/sound.rs`）。

```mermaid
flowchart LR
    Main["src/main.rs (CLI 与 iced 启动)"] --> UI["src/ui (PuzzleApp 与 Canvas 绘制)"]
    UI -->|同步更新与事件| Games["src/games (tiling, memory, sokoban)"]
    UI -->|同步进度与记录| Meta["src/meta (MetaState, Profile, WorldMap, Registry)"]
    UI -->|trait 与纯规则| Core["src/core (GamePlugin, Game, HintProvider, progression)"]
    Games -->|trait 与纯规则| Core
    Meta -->|ProgressionSink 与规则| Core
    UI -->|异步 tokio::task::spawn_blocking| Solver["src/games/tiling/solver.rs (Solver + CancelFlag)"]
    UI -->|sound::play| Sound["src/sound.rs (常驻工作线程 + rodio 正弦波)"]
    Meta -->|原子 JSON 读写与隔离| Store["OS data_dir/logic-wood-puzzle/ (profile, best_times, best_steps)"]
    Games -->|原子 JSON 读写与隔离| Save["OS data_dir/logic-wood-puzzle/save.json"]
    UI -->|经 meta.data_dir 读写标记| Tut["OS data_dir/logic-wood-puzzle/tutorial_done"]
```

## 子目录与系统边界

- **应用源码（`src`）**：[`./src/README.md`](./src/README.md) — 二进制入口（`--smoke` 无头校验、CJK 字体探测、暗木主题、插件注册、启动签到）与懒启动常驻 `rodio` 音频线程（`sound.rs`）。
  - **核心抽象（`src/core`）**：[`./src/core/README.md`](./src/core/README.md) — 跨游戏 trait（`GamePlugin`、`Game`、`HintProvider`、`DifficultyScorer`、`ProgressionSink`）、核心枚举（`GameKind`、`Language`、`HintLevel`、`Tier`）及纯经济/星级/提示代价计算。
  - **游戏插件（`src/games`）**：[`./src/games/README.md`](./src/games/README.md) — 可玩游戏子模块与跨游戏胜利集成测试：
    - **铺块拼图（`src/games/tiling`）**：[`./src/games/tiling/README.md`](./src/games/tiling/README.md) — 11 种类型 / 19 块积木、`6×12` 底层网格（`active_cols` 钳制至 `1..=12`，可玩模式 `<= 11`）、带对称剪枝的可取消位图 DFS 求解器、约束分析 L1–L2 + 求解器 L3–L4 提示、难度评分、输入、i18n 与原子版本化存档。
    - **记忆翻牌（`src/games/memory`）**：[`./src/games/memory/README.md`](./src/games/memory/README.md) — 4 难度翻牌状态机、高位 LCG 洗牌、预览/失配计时器、L1–L3 渐进提示 + L4 自动求解，以及供统一星级使用的 `max_hint_used()`。
    - **推箱子（`src/games/sokoban`）**：[`./src/games/sokoban/README.md`](./src/games/sokoban/README.md) — XSB 解析器（校验箱子数 == 目标数）、12 个可解内置关卡与懒计算 BFS 最优步数、推箱/撤销/重做、边界安全的角落死锁检测、键盘/点击输入、i18n 与最佳步数辅助。
  - **Meta 层（`src/meta`）**：[`./src/meta/README.md`](./src/meta/README.md) — `MetaState`（`ProgressionSink`）、原子持久化的玩家档案（含损坏隔离）、防时钟回拨每日签到、`WorldMap` 区域解锁推导与 `Registry`。
  - **UI 壳层与画布渲染（`src/ui`）**：[`./src/ui/README.md`](./src/ui/README.md) — `PuzzleApp`（52 变体 `Message`、暗木主题与弹窗、合集首页 Meta HUD 与档位切换、真实 `dt` 的 16ms 记忆翻牌订阅、后台求解器生命周期）及程序化木质绘制（`draw.rs`）。
- **构建脚本（`scripts`）**：[`./scripts/README.md`](./scripts/README.md) — macOS 未签名 `.app` 打包脚本（自动注入 `Cargo.toml` 版本号并在退出时清理临时目录）与 `Info.plist.template`。

## 验证命令

- 单元测试与集成测试：`cargo test`（共 `315` 个测试）
- Release 求解性能预算：`cargo test --release -- perf_under_100ms_release`
- 代码检查与格式：`cargo clippy --all-targets -- -D warnings` 与 `cargo fmt -- --check`

## 截图

> TODO: 添加游戏截图（主菜单合集首页 + 一款游戏画面）。通过本地 release 构建截图后内嵌或放 `assets/`。

## 游戏

### 铺块拼图（Tiling Puzzle）
旗舰游戏。将 19 块、11 种类型（10 种形状 + 1 块单格补位）的木质积木拖拽、旋转、翻转后填满 6×11 底盘。
- 三种模式：全盘挑战 (6×11)、阶梯闯关 (5 关：6×4 → 6×6 → 6×9 → 6×10 → 6×11)、自由拼图
- 创意拼图模式：5 种预设图案（机器人、小花、火箭、爱心、小屋），完成后触发庆祝动画（不计入 Meta 奖励）
- 首次启动教程：5 步新手引导
- 内置回溯求解器（u128 位图 + 相同积木对称剪枝，大底盘毫秒级求解），支持完整解法动画
- 鼠标拖拽自动吸附网格，R 旋转 / F 翻转，右键移除，撤销/重做（拖拽中禁止撤销/重做）

### 记忆翻牌（Memory Match）
翻牌配对拼图 —— 合集第二款游戏。
- 四个难度：Beginner (4×3)、Easy (4×4)、Medium (6×4)、Hard (6×5)
- 自适应缩放布局，15 种两两可区分的木质色板与雕刻几何纹样（色盲安全）
- 实时预览与失配计时器，L1–L3 渐进提示（L2 偷看直接展示牌面）+ L4 自动完成，均接入 Meta 经济规则

### 推箱子（Sokoban）
顺序推动拼图 —— 合集第三款游戏。
- 12 个可解手作关卡（`sokoban_intro_1..6`、`sokoban_beginner_1..6`），含 XSB 解析器（校验箱子数 == 目标数）与懒计算 BFS 标准步数（Par）
- 可滚动选关列表，显示 Par、个人最佳步数（Best）与已获星级
- 鼠标相邻格点击移动（带悬停提示）或键盘控制（方向键 / WASD），支持撤销/重做/重置
- 角落死锁检测直接在死锁箱子上渲染赤陶警示 + `×` 标记，并在界面顶部展示死锁提示条
- 通关已接入 `MetaState::complete_level` 与 `best_steps` 记录

### 数独（Sudoku，规划中）
已在 `GameKind` 枚举（`src/core/kinds.rs`）中声明，并在合集首页显示为置灰的 **「敬请期待 / Coming Soon」** 占位条目，**尚未实现**，预留给未来版本。

## Meta 层（Phase A 已完成，Phase B 首页 HUD 已上线）
跨游戏 Meta 进度层（木金币、统一 0–3 星、经验与等级、每日连续签到、萌新/匠人/大师档位经济）已通过 `ProgressionSink::complete_level` 接入铺块拼图、记忆翻牌与推箱子。
- **合集首页 Meta HUD**：实时显示当前木金币、总星数、等级/经验、连续签到天数与今日奖励，并提供交互式**档位切换器**（萌新 Sprout / 匠人 Artisan / 大师 Master）。
- **Phase B/C 规划项**：交互式世界地图 UI、2/3 区域关卡内容、金币消耗（商店/外观）与成就引擎。详见 `docs/meta-layer-spec.md`。

## 提示系统（LOG-8）
统一的分档位四级提示经济契约（`crate::core::HintLevel`、`resolve_hint`、`meta.charge_hint`），各游戏实现现状：
- **铺块拼图**（实现 `crate::core::HintProvider` 的 `TilingHintProvider`）：
  - **L1 nudge（轻推）**—— 高亮最受约束的区域（廉价启发式，不调用求解器）
  - **L2 direction（方向）**—— 在托盘中高亮下一步应关注的积木类型，不给出底盘位置
  - **L3 exact（精确）**—— 揭示下一个精确落子（从**当前**状态异步重新求解）
  - **L4 auto-solve（自动求解）**—— 播放完整解法序列（始终 0★，不刷新 `best_times`）
- **记忆翻牌**（独立三级渐进提示 + L4 自动完成，经 `resolve_hint` / `meta.charge_hint` 计费并受每难度 `hint_limit()` 上限约束）：
  - **L1** 闪烁一对未配对区域，**L2** 金框翻看目标牌面，**L3** 直接配对一组，**L4** 完成剩余配对（0★，大师档禁用）。
- **推箱子**：暂未实现 `HintProvider` 与提示按钮（提供角落死锁高亮/提示条与 BFS 标准步数）。

铺块提示从玩家当前所在状态重新求解，而非原始关卡；死局会被检测并上报。

## 视觉系统
手绘**木质美学**（LOG-6/LOG-36，spec：`docs/visual-system.md`），采用暗核桃木应用主题（`iced::Theme::Dark` + `#1F1812` 页面底色与 `#3A2318` 弹窗面板），取代了早期的 Liquid Glass 皮肤。
- 单一光源（左上方，315°）：斜面木质积木，高光/阴影方向一致
- 木纹渐变与纹理线（暖纹 + 暗纹）、节疤、投影 —— 全部 canvas 程序化绘制，无外部图片资源
- **色盲安全纹理签名**（`TextureSig`）：11 种铺块积木各有成对不同的「`GrainDirection` + 节疤数（`0..=2`）+ `NotchPos`」组合；记忆翻牌 15 种牌面具备独立木染色 + 雕刻几何纹样 + 编号
- **三阶段胜利动画**（LOG-35）

## 操作说明（铺块拼图与全局）

| 操作 | 方式 |
|------|------|
| 返回合集首页 | 按 Esc 键（任意界面） |
| 放置积木 | 从右侧托盘拖拽到底盘 |
| 旋转积木 | 按 R 键（拖拽中或悬停在底盘积木上） |
| 翻转积木 | 按 F 键（拖拽中或悬停在底盘积木上） |
| 移除积木 | 右键点击底盘上的积木 |
| 拾取积木 | 左键点击底盘上的积木 |
| 撤销 | Ctrl+Z (macOS: Cmd+Z) |
| 重做 | Ctrl+Shift+Z (macOS: Cmd+Shift+Z) |
| 帮助面板 | 按 H 键 |

其余功能：计时器与每模式最佳成绩记录（原子持久化）、音效反馈（常驻线程 rodio 程序合成，可开关）、积木计数器（已放置/剩余 + 面积）、难度统计（尝试次数、提示使用次数）、可折叠设置面板、中英文切换（无 CJK 字体时自动锁定英文）、跨局 30 分钟休息提醒、铺块状态持久化（点击「新游戏」离开未胜利局时自动原子保存 `save.json`，可在合集首页或选模式页继续；读档后单次消费并删除）。

## 积木配置（铺块拼图）

19 块积木，11 种类型（10 种形状 + 1 块单格补位），总面积 66 格 = 6×11：

| 编号 | 形状 | 面积 | 数量 | 木质色板 |
|------|------|------|------|----------|
| A | I-3 长条 | 3 | 2 | 赤陶 Terracotta |
| B | I-4 长条 | 4 | 2 | 琥珀 Amber |
| C | O 方块 | 4 | 2 | 蜜糖 Honey |
| D | 小 L 型 | 3 | 4 | 鼠尾草绿 Sage |
| E | 大 L 型 | 4 | 2 | 青色 Teal |
| F | T 型 | 4 | 1 | 钴蓝 Cobalt |
| G | Z 型 | 4 | 1 | 紫水晶 Amethyst |
| H | 小凸型 | 4 | 2 | 玫瑰 Rose |
| I | I-2 短条 | 2 | 1 | 原木 Natural Wood |
| J | U 型 | 5 | 1 | 海军蓝 Navy |
| - | 单格补位 (Filler) | 1 | 1 | 象牙白 Ivory |

每种类型还有成对唯一的 `TextureSig`（`GrainDirection` + 节疤 + `NotchPos`）用于色盲无障碍。

## 构建与运行

### 环境要求

- Rust **1.87+**（`rust-version = "1.87"`，推荐 stable）
- macOS / Linux / Windows

### macOS

```bash
cargo build --release
./target/release/logic-wood-puzzle
```

### Linux (Ubuntu/Debian)

```bash
# 安装依赖
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libvulkan-dev libasound2-dev

# 确保有 CJK 字体（可选，无 CJK 字体时自动使用英文界面）
sudo apt install fonts-noto-cjk

cargo build --release
./target/release/logic-wood-puzzle
```

### Windows

```bash
cargo build --release
.\target\release\logic-wood-puzzle.exe
```

## 测试

```bash
cargo test
cargo test --release -- perf_under_100ms_release
```

**315 个测试**全过（`0` 失败、`0` 忽略、`0` clippy 警告）—— 含单元测试、属性测试（[proptest](https://github.com/proptest-rs/proptest)）、画布绘制与输入测试、持久化与音频测试、meta 层经济与区域解锁回归套件、跨游戏胜利条件与 UI 集成测试。

## 项目结构

```text
assets/
├── logo.svg                         # 矢量品牌图 / 图标源文件
├── logo.icns                        # macOS 应用图标包
└── logic-wood-puzzle.desktop        # Linux 桌面入口文件
scripts/
├── build-macos-app.sh               # 未签名 macOS .app 打包脚本（自动注入 Cargo.toml 版本号）
└── Info.plist.template              # macOS bundle 属性清单模板
src/
├── main.rs                          # 应用入口、--smoke、字体加载、Theme::Dark、启动签到
├── sound.rs                         # 懒启动常驻线程 rodio 程序合成音效
├── core/                            # 跨游戏共享的类型与纯规则
│   ├── mod.rs                       #   模块根 + re-export
│   ├── kinds.rs                     #   GameKind 枚举（Tiling/Memory/Sudoku/Sokoban）
│   ├── traits.rs                    #   Game + GamePlugin trait（插件架构）
│   ├── hint.rs                      #   HintProvider trait —— 四级提示契约（LOG-8）
│   ├── difficulty.rs                #   DifficultyScorer 难度评分器（LOG-7）
│   ├── progression.rs               #   Tier, HintLevel, CompletionReport, MetaDelta, ProgressionSink
│   └── language.rs                  #   Language 枚举
├── games/                           # 每款游戏一个子模块 + 跨游戏测试
│   ├── mod.rs                       #   模块根
│   ├── victory_integration_tests.rs #   跨游戏胜利条件集成测试
│   ├── tiling/                      #   铺块拼图（animation/block/board/creative/difficulty/hint/i18n/input/persistence/solver/state）
│   ├── memory/                      #   记忆翻牌（mod/state）
│   └── sokoban/                     #   推箱子（i18n/input/level/mod/persistence/state）
├── meta/                            # 跨游戏 meta 层（LOG-9）
│   ├── mod.rs                       #   模块根 + 回归套件
│   ├── state.rs                     #   MetaState —— 金币/星星/经验/等级/签到/地图/最佳记录
│   ├── profile.rs                   #   持久化玩家档案（原子写入 + 损坏隔离）
│   ├── registry.rs                  #   GamePlugin 注册表（game-picker 真相源）
│   ├── map.rs                       #   区域渐进解锁世界地图
│   ├── regression.rs                #   经济回归测试（LOG-30）
│   └── region_unlock_regression.rs  #   区域解锁集成测试（LOG-34）
└── ui/
    ├── mod.rs                       #   iced 应用框架、暗木视图、首页 Meta HUD、档位切换、求解生命周期
    └── draw.rs                      #   Canvas 绘制（木质视觉系统、自适应记忆翻牌、推箱子死锁/悬停）
docs/
├── product-spec.md                  # 实体硬件产品说明书（V1.1）
├── requirements.md                  # 铺块拼图单品需求（历史 §1）
├── requirements-collection.md       # 合辑增量需求文档
├── design.md                        # 铺块拼图单品架构（历史 §1）
├── design-collection.md             # 合辑增量架构设计
├── meta-layer-spec.md               # meta 进度层 spec（LOG-9）
├── user-guide.md                    # 玩家指南
├── visual-system.md                 # 木质视觉系统主 spec（LOG-6）
└── visual-tiling-reskin.md          # 铺块拼图重皮 spec（LOG-6）
```

## 技术栈

- **语言**：Rust（`1.87+`）
- **GUI**：[iced](https://github.com/iced-rs/iced) 0.13（Elm Architecture，`Theme::Dark`）
- **渲染**：iced Canvas widget（程序化木质纹理，无图片资源）
- **音频**：[rodio](https://github.com/RustAudio/rodio) 0.19（常驻线程程序合成正弦波，无外部音频文件）
- **测试**：[proptest](https://github.com/proptest-rs/proptest)（属性测试）+ 集成/回归套件
- **架构**：Model-View-Update (Elm) + GamePlugin 注册表

## 许可证

[MIT](LICENSE)
