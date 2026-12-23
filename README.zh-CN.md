# 益智木质拼图 Logic Wood Puzzle

[English](README.md) | 简体中文

## 系统概览

基于 Rust + [iced](https://github.com/iced-rs/iced) 0.13 构建的桌面拼图游戏**合集**。三款可玩游戏 —— 木块拼图、记忆翻牌、推箱子 —— 共享同一套手绘木质视觉系统、统一的跨游戏 Meta 进度层（`ProgressionSink`：免费三步渐进提示 / 工坊印章册 / 桌面材质解锁 / 真实通关仪式）以及分档位提示支持。可在合集主菜单直接切换游戏与难度档位。

运行时，crate 入口（`src/main.rs`）探测并加载系统 CJK 字体（将识别到的字体族同步至 `src/ui`）、启用 `iced::Theme::Dark`、构建 `MetaState`（加载持久化档案、记录与 `settings.json`，无 CJK 字体时自动回退英文）、将三款游戏插件注册到注册表、在 GUI 启动时执行每日签到，并以 Elm 架构（`update` / `view` / `subscription`）启动 `PuzzleApp`（`src/ui`）。三款可玩游戏（木块拼图、记忆翻牌、推箱子）已全部实现**跨游戏 `crate::core` Trait 完全对齐**（`GamePlugin`、`Game`、`HintProvider`、`DifficultyScorer`），且 `src/games/` 下**零 `crate::ui` 反向依赖**。`PuzzleApp` 将各游戏自有输入（`TilingInput`、`MemoryInput`、`SokobanMessage`）翻译为壳层消息，将跨游戏进度与原子 JSON 持久化委托给 `src/meta`，将铺块回溯求解卸载到 Tokio 阻塞线程池（带可取消令牌），并通过单个懒启动常驻音频线程解码 7 份木质 Foley WAV (`assets/audio/`)（`src/sound.rs`）。

```mermaid
flowchart LR
    Main["src/main.rs (CLI 与 iced 启动)"] --> UI["src/ui (按界面拆分的 PuzzleApp 与 Canvas 绘制)"]
    UI -->|同步更新与 Game::handle_event| Games["src/games (tiling, memory, sokoban — 零 crate::ui 导入)"]
    UI -->|同步进度、设置与记录| Meta["src/meta (MetaState, Profile, Settings, WorldMap, Registry)"]
    UI -->|trait 与纯规则| Core["src/core (GamePlugin, Game, HintProvider, DifficultyScorer, progression)"]
    Games -->|trait 与纯规则| Core
    Meta -->|ProgressionSink 与规则| Core
    UI -->|异步 tokio::task::spawn_blocking| Solver["src/games/tiling/solver.rs (Solver + CancelFlag)"]
    UI -->|sound::play| Sound["src/sound.rs (常驻工作线程 + rodio 正弦波)"]
    Meta -->|原子 JSON 读写与隔离| Store["OS data_dir/logic-wood-puzzle/ (profile, settings, best_times, best_steps)"]
    Games -->|原子 JSON 读写与隔离| Save["OS data_dir/logic-wood-puzzle/save.json"]
    UI -->|经 meta.data_dir 读写标记| Tut["OS data_dir/logic-wood-puzzle/tutorial_done"]
```

## 子目录与系统边界

- **应用源码（`src`）**：[`./src/README.md`](./src/README.md) — 二进制入口（`--smoke` 无头校验、CJK 字体探测、暗木主题、插件注册、启动签到）与懒启动常驻 `rodio` 音频线程（`sound.rs`）。
  - **核心抽象（`src/core`）**：[`./src/core/README.md`](./src/core/README.md) — 跨游戏 trait（`GamePlugin`、`Game`、`HintProvider`、`DifficultyScorer`、`ProgressionSink`）、核心枚举（`GameKind`、`Language`、`HintLevel`、`Tier`）及纯经济/星级/提示代价计算。
  - **游戏插件（`src/games`）**：[`./src/games/README.md`](./src/games/README.md) — 三款可玩游戏子模块（全量 `GamePlugin` / `Game` / `HintProvider` / `DifficultyScorer` 对齐、零 `crate::ui` 反向依赖）与跨游戏胜利集成测试：
    - **木块拼图（`src/games/tiling`）**：[`./src/games/tiling/README.md`](./src/games/tiling/README.md) — 11 种类型 / 19 块积木、`6×12` 底层网格与永久障碍格（`Board.blocked`）、24 关 4 章带障碍阶梯棋盘（`stages.rs`）、26 款 5 分类创意剪影蓝图（`creative.rs`）、本地确定性每日种子（`daily.rs`，零断签惩罚）、带对称剪枝的可取消位图 DFS 求解器、约束分析 L1–L2 + 求解器 L3–L4 提示（`TilingHintProvider`）、`TilingDifficultyScorer`、解耦输入 `TilingInput`、i18n 与原子版本化存档。
    - **记忆翻牌（`src/games/memory`）**：[`./src/games/memory/README.md`](./src/games/memory/README.md) — 4 难度翻牌状态机、高位 LCG 洗牌、单人模式 + 本地双人同屏（`MemoryPlayMode`、`PlayerTurn`、配对奖励回合、P1/P2 计分与胜者仪式）、预览/失配计时器、`core::Game` 自适应布局与点击命中（`MemoryInput`）、`MemoryHintProvider`（L1–L4）、`MemoryDifficultyScorer`，以及供统一星级使用的 `max_hint_used()`。
    - **推箱子（`src/games/sokoban`）**：[`./src/games/sokoban/README.md`](./src/games/sokoban/README.md) — XSB 解析器（校验箱子数 == 目标数）、54 关 4 章手工关卡（Intro 12 / Beginner 14 / Intermediate 14 / Advanced 14）与懒计算 BFS 最优步数、外置 `.xsb`/`.txt`/`.json` 关卡包与内置 4 关 `assets/packs/workshop_bonus.xsb`（`pack.rs`）、推箱/撤销/重做、循环安全的双箱 / 2×2 冻结死锁检测、有界 BFS `SokobanHintProvider`（L1–L4）、`SokobanDifficultyScorer`、键盘/点击 `SokobanMessage`、i18n 与最佳步数辅助。
  - **Meta 层（`src/meta`）**：[`./src/meta/README.md`](./src/meta/README.md) — `MetaState`（`ProgressionSink`）、工坊印章册与材质里程碑解锁的原子持久化玩家档案（含 `.corrupt` 隔离）、持久化用户设置 `Settings`（`settings.json`：`language`、`sound_enabled`、`tier`、`theme`、`material: DesktopMaterial`，原子写入 + `.corrupt` 隔离）、`WorldMap` 区域解锁推导与 `Registry`。
  - **UI 壳层与画布渲染（`src/ui`）**：[`./src/ui/README.md`](./src/ui/README.md) — 按界面拆分的 `PuzzleApp`（`mod.rs`、`theme.rs`、`svg_assets.rs`、`home.rs`、`meta_hud.rs`、`tiling.rs`、`memory.rs`、`sokoban.rs`、`draw.rs`；71 变体 `Message`、4 款实装工艺桌面材质与首页切换器、铺块 24 关/26 蓝图/每日种子与雕刻障碍格画布、记忆翻牌单人+双人轮次木牌与胜者仪式、推箱子 5 页签 54 关+自定义关卡包、零豆腐块字形约束、后台求解器生命周期）。
- **构建脚本与 CI/打包（`scripts` / `.github/workflows`）**：[`./scripts/README.md`](./scripts/README.md) — macOS 未签名 `.app` 打包脚本（由 `1024×1024` 方形 `assets/icon.svg` 经 `--keep-aspect-ratio` 生成标准 10 尺寸 `assets/logo.icns`，自动注入 `Cargo.toml` 版本号并在退出时清理临时目录）与 `Info.plist.template`；CI 运行三平台（Linux / macOS / Windows）Clippy 矩阵；Linux RPM 打包通过 `fpm` 直接复用已构建的 `.deb` 产物。

## 验证命令

- 单元测试与集成测试：`cargo test`（共 **`447`** 个测试，`0` 失败、`0` 忽略）
- Release 求解性能预算：`cargo test --release -- perf_under_100ms_release`（实测 `0.02s`，远低于 `< 100ms` 预算）
- 代码检查与格式：`cargo clippy --all-targets -- -D warnings`（`0` 警告，三平台 CI 矩阵）与 `cargo fmt -- --check`

## 截图

| 合集首页 (日光工坊) | 合集首页 (深胡桃夜间) | 木块拼图 |
|:-:|:-:|:-:|
| ![合集首页](assets/screenshots/home.png) | ![合集首页 (Walnut)](assets/screenshots/home_walnut.png) | ![木块拼图](assets/screenshots/tiling.png) |
| **记忆翻牌（Memory Match）** | **推箱仓库（Sokoban）** |
| ![记忆翻牌](assets/screenshots/memory.png) | ![推箱仓库](assets/screenshots/sokoban.png) |

## 游戏

### 木块拼图（Tiling Puzzle）
旗舰游戏。将 19 块、11 种类型（10 种形状 + 1 块单格补位）的木质积木拖拽、旋转、翻转后填满 6×11 底盘或异形带障碍棋盘（`Board.blocked`）。
- **24 关 4 章手工带障碍阶梯棋盘**（`stages.rs`：工坊入门 / 切角木框 / 木栓棋盘 / 大师剪影），另含全盘挑战 (6×11) 与自由拼图，展示每关已获星级与个人最佳用时
- **26 款 5 分类创意剪影蓝图**（`creative.rs`：自然 / 动物 / 建筑 / 载具 / 工坊），完成后触发庆祝动画（不计入 Meta 奖励）
- **本地确定性每日种子挑战**（`daily.rs`）：按日历日期本地生成 guaranteed-solvable 谜题，零连签/零断签惩罚
- 内置回溯求解器（u128 位图 + 障碍掩码 + 相同积木对称剪枝，release 下 `0.02s` 求解大底盘），支持完整解法动画
- 鼠标拖拽自动吸附网格，屏幕内与键盘 R 旋转 / F 翻转，右键移除，撤销/重做（拖拽中禁止撤销/重做），经 `TilingInput` 完全解耦

### 记忆翻牌（Memory Match）
翻牌配对拼图 —— 合集第二款游戏，已实现 `core::Game` / `HintProvider` / `DifficultyScorer` 完整 Trait 对齐。
- 四个难度：Beginner (4×3)、Easy (4×4)、Medium (6×4)、Hard (6×5)
- **单人模式与本地双人同屏（2-Player Local Co-Play）**：轮次木牌（`P1`/`P2`）、配对奖励回合、实时双方计分与胜者/平局仪式
- 自适应缩放布局（`games/memory/input.rs` 与 `ui/draw.rs` 布局一致并有单测守护），15 款木刻自然图腾 SVG（色盲安全）
- 实时预览与失配计时器，`MemoryHintProvider` 免费渐进 L1–L3 提示（L2 偷看直接展示牌面）+ L4 自动完成

### 推箱子（Sokoban）
顺序推动拼图 —— 合集第三款游戏，已实现 `core::Game` / `HintProvider` / `DifficultyScorer` 完整 Trait 对齐。
- **54 关 4 章手工精选关卡**（入门 Intro 12 / 初级 Beginner 14 / 进阶 Intermediate 14 / 大师 Advanced 14），含 XSB 解析器（校验箱子数 == 目标数）与懒计算 BFS 标准步数（Par）
- **外置 `.xsb`/`.txt`/`.json` 关卡包**（`pack.rs`）与内置 4 关 `assets/packs/workshop_bonus.xsb`，可在「自定义关卡包」页签实时加载游玩
- 5 页签分章与自定义包选关列表（显示 Par、个人最佳步数 Best 与已获星级）与紧凑单行游玩工具栏
- 鼠标相邻格点击移动（带悬停提示）或键盘控制（方向键 / WASD），支持撤销/重做/重置
- **循环安全的双箱 / 2×2 冻结死锁检测**（识别单箱墙角、贴墙横向/纵向双箱互锁、2×2 箱/墙死锁块），直接在死锁箱子上渲染赤陶警示 + `×` 标记，并在界面顶部展示死锁提示条
- **有界 BFS L1–L4 提示**（`提示` 渐进 L1→L2→L3 并在画布渲染蜜金箱框、推箱方向箭头与鼠尾草绿移动目标/箭头；`单步解法` 执行 L4 最优单步）
- 通关已接入 `MetaState::complete_level` 与 `best_steps` 记录（L4 自动求解不覆盖 `best_steps`）

### 数独（Sudoku，规划中）
已在 `GameKind` 枚举（`src/core/kinds.rs`）中声明，并在合集首页显示为置灰的本地化 **「数独 (敬请期待)」 / 「Sudoku (Coming Soon)」** 占位条目，**尚未实现**，预留给未来版本。

## Meta 层（Phase A 已完成，Phase B 首页 HUD 与设置持久化已上线）
跨游戏 Meta 进度层（木金币、统一 0–3 星、经验与等级、每日连续签到、萌新/匠人/大师档位经济与用户偏好持久化）已通过 `ProgressionSink::complete_level` 接入木块拼图、记忆翻牌与推箱子。
- **合集首页 Meta HUD 与持久化设置**：实时显示当前木金币、总星数、等级/经验、连续签到天数与今日奖励、纯本地化游戏标题，并提供交互式**档位切换器**（萌新 Sprout / 匠人 Artisan / 大师 Master）；用户偏好（`language`、`sound_enabled`、`tier`）原子持久化至 `settings.json`（含 `.corrupt` 隔离）。
- **Phase B/C 规划项**：交互式世界地图 UI、2/3 区域关卡内容、金币消耗（商店/外观）与成就引擎。详见 `docs/MASTER-SPEC.md`。

## 提示系统与跨游戏 Trait 全对齐（LOG-8）
全部三款可玩游戏均已实现 `crate::core::Game`、`crate::core::HintProvider`（L1–L4）与 `crate::core::DifficultyScorer`，且 `src/games/` 零 `crate::ui` 反向依赖。提示统一经由 `resolve_hint` / `meta.charge_hint` 计费，通关统一按 `star_from_hint_max` 结算星级：
- **木块拼图**（`TilingHintProvider`）：
  - **L1 nudge（轻推）**—— 高亮最受约束的区域（廉价启发式，不调用求解器）
  - **L2 direction（方向）**—— 在托盘中高亮下一步应关注的积木类型，不给出底盘位置
  - **L3 exact（精确）**—— 揭示下一个精确落子（从**当前**状态异步重新求解）
  - **L4 auto-solve（自动求解）**—— 播放完整解法序列（始终 0★，不刷新 `best_times`）
- **记忆翻牌**（`MemoryHintProvider`，受每难度 `hint_limit()` 上限约束）：
  - **L1** 闪烁一对未配对区域，**L2** 金框翻看目标牌面，**L3** 直接配对一组，**L4** 完成剩余配对（0★，大师档禁用）。
- **推箱子**（`SokobanHintProvider`，带无损冻结死锁剪枝的有界 BFS）：
  - **L1** 蜜金外框高亮最短路径上下一步要推的箱子，**L2** 在箱子上叠加推动方向箭头，**L3** 鼠尾草绿高亮角色精确下一步移动与方向箭头，**L4（`单步解法`）** 沿最短路径自动执行一步（0★，不刷新 `best_steps`，大师档禁用）。

铺块与推箱子提示均从玩家当前局面实时重新求解，死局会被检测并上报且不扣金币。

## 视觉系统与工艺桌面材质（v0.4）
手绘**阳光手作益智木盒（Sunlit Craft Workshop）**美学（主规格：[`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md)），内置 **4 款实装工艺桌面材质**，可通过首页「材质」切换器即时换肤并持久化至 `settings.json`：
- **`SunlitBirch`（日光原木）**（默认浅色）与 **`WarmWalnut`（深胡桃夜色）** — 开箱即用
- **`SageFelt`（鼠尾草毛毡）**（累计 **6 枚工坊印章**自动解锁）与 **`HoneyCedar`（蜂蜜雪松）**（累计 **12 枚工坊印章**自动解锁）
- 配套 30+ 定制 SVG 素材（`assets/svg/`）、7 份真实木质 Foley WAV（`assets/audio/`）与专属 `1024×1024` 方形木牌应用图标（`assets/icon.svg` → 标准 10 尺寸 `assets/logo.icns`）。
- 单一光源（左上方，315°）：斜面木质积木，高光/阴影方向一致
- 木纹渐变与纹理线（暖纹 + 暗纹）、节疤、投影 —— 全部 canvas 程序化绘制，无外部位图贴图
- **色盲安全纹理签名**（`TextureSig`）：11 种铺块积木各有成对不同的「`GrainDirection` + 节疤数（`0..=2`）+ `NotchPos`」组合；记忆翻牌 15 种牌面具备独立木染色 + 雕刻几何纹样 + 编号；推箱子死锁箱子叠加 `×` 标记
- **零豆腐块字形与本地化规范**：运行时 UI 与 i18n 字符串杜绝 emoji 和易缺字 Unicode 符号（由单元测试强制守护），合集首页严格按当前语言展示游戏标题
- **三阶段胜利动画**（LOG-35）

## 操作说明（木块拼图与全局）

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

其余功能：计时器与每模式最佳成绩记录（原子持久化）、用户设置持久化（`settings.json`：语言、音效开关、难度档位，原子写入 + `.corrupt` 隔离）、音效反馈（常驻线程 rodio 程序合成，可开关）、积木计数器（已放置/剩余 + 面积）、难度统计（尝试次数、提示使用次数）、可折叠设置面板、中英文切换（无 CJK 字体时自动锁定英文）、跨局 30 分钟休息提醒、铺块状态持久化（点击「新游戏」离开未胜利局时自动原子保存 `save.json`，可在合集首页或选模式页继续；读档后单次消费并删除）。

## 积木配置（木块拼图）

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

**447 个测试**全过（`0` 失败、`0` 忽略、三平台 CI 矩阵 `0` clippy 警告；`perf_under_100ms_release` 实测 `0.02s`）—— 含单元测试、属性测试（[proptest](https://github.com/proptest-rs/proptest)）、跨游戏 Trait 全对齐测试、v0.4 铺块 24 关/26 蓝图/每日种子求解测试、推箱子 54 关与外置关卡包解析测试、记忆翻牌双人同屏测试、桌面材质解锁与持久化测试、画布绘制与输入测试、档案与设置持久化及音频测试、meta 层回归套件、跨游戏胜利条件及 UI / 零豆腐块字形集成测试。

## 项目结构

```text
assets/
├── audio/                           # 7 份内嵌木质 Foley WAV 音效
├── packs/                           # 内置外置格式推箱子关卡包
│   └── workshop_bonus.xsb           #   4 关 Workshop Bonus 扩展包 (.xsb)
├── svg/                             # 30+ 定制 SVG（木盒卡片、顶栏图标、15 款木刻图腾）
├── icon.svg                         # 专属 1024×1024 方形木牌应用图标源文件
├── logo.svg                         # 矢量品牌图（保留用于 README / 横幅）
├── logo.icns                        # 标准 10 尺寸 macOS 应用图标包
├── logic-wood-puzzle.desktop        # Linux 桌面入口文件
└── screenshots/                     # 已验证的 release 构建实机截图
    ├── home.png                     #   合集首页 (v0.4 日光桦木 + 材质切换器)
    ├── home_walnut.png              #   合集首页 (深胡桃夜色)
    ├── tiling.png                   #   木块拼图 (Rotate/Flip buttons & 19-block tray)
    ├── memory.png                   #   记忆翻牌 (15 carved wooden nature totems)
    └── sokoban.png                  #   推箱仓库 (carved wooden puppet & single-line toolbar)
scripts/
├── build-macos-app.sh               # 未签名 macOS .app 打包脚本（icon.svg -> 10 尺寸 .icns，注入版本号）
└── Info.plist.template              # macOS bundle 属性清单模板
src/
├── main.rs                          # 应用入口、--smoke、字体加载、材质主题、启动签到
├── sound.rs                         # 7 份内嵌木质 Foley WAV 的懒启动常驻 rodio 音频线程
├── core/                            # 跨游戏共享的类型与纯规则
│   ├── mod.rs                       #   模块根 + re-export
│   ├── kinds.rs                     #   GameKind 枚举（Tiling/Memory/Sudoku/Sokoban）
│   ├── traits.rs                    #   Game + GamePlugin trait（插件架构）
│   ├── hint.rs                      #   HintProvider trait —— 四级提示契约（LOG-8）
│   ├── difficulty.rs                #   DifficultyScorer 难度评分器（LOG-7）
│   ├── progression.rs               #   Tier, HintLevel, CompletionReport, MetaDelta, ProgressionSink
│   └── language.rs                  #   Language 枚举
├── games/                           # 每款游戏一个子模块 + 跨游戏测试（零 crate::ui 反向依赖）
│   ├── mod.rs                       #   模块根
│   ├── victory_integration_tests.rs #   跨游戏胜利条件集成测试
│   ├── tiling/                      #   木块拼图（animation/block/board/creative/daily/difficulty/hint/i18n/input/mod/persistence/solver/stages/state）
│   ├── memory/                      #   记忆翻牌（difficulty/hint/input/mod/state —— 单人 + 双人同屏）
│   └── sokoban/                     #   推箱子（difficulty/hint/i18n/input/level/mod/pack/persistence/state —— 54 关 + 外置关卡包）
├── meta/                            # 跨游戏 meta 层与用户设置持久化（LOG-9）
│   ├── mod.rs                       #   模块根 + re-export（`MetaState`, `ThemeMode`, `DesktopMaterial`）
│   ├── state.rs                     #   MetaState —— 印章/星星/材质/地图/设置/最佳记录
│   ├── profile.rs                   #   持久化玩家档案（工坊印章册、材质解锁、原子写入 + 损坏隔离）
│   ├── settings.rs                  #   持久化用户设置（`language`/`sound_enabled`/`tier`/`theme`/`material`）
│   ├── registry.rs                  #   GamePlugin 注册表（game-picker 真相源）
│   ├── map.rs                       #   区域渐进解锁世界地图
│   ├── regression.rs                #   工艺 Meta 回归测试
│   └── region_unlock_regression.rs  #   区域解锁集成测试
└── ui/                              # 按界面拆分的 Elm 壳层与程序化木质绘制
    ├── mod.rs                       #   PuzzleApp 根状态（71 变体 Message、分发、订阅、canvas::Program、共享样式）
    ├── theme.rs                     #   4 款桌面材质调色板（`SunlitBirch`/`WarmWalnut`/`SageFelt`/`HoneyCedar`）与控件样式
    ├── svg_assets.rs                #   30+ 内嵌定制 SVG 资源
    ├── home.rs                      #   合集首页（纯本地化标题、材质切换器、继续存档、顶层导航）
    ├── meta_hud.rs                  #   首页 Meta HUD、材质切换器、档位切换、持久化设置处理
    ├── tiling.rs                    #   铺块视图（24 关阶梯/26 创意蓝图/每日种子/游玩）、求解器生命周期
    ├── memory.rs                    #   记忆翻牌视图（单人 + 双人同屏轮次木牌与胜者仪式）、真实 dt 计时
    ├── sokoban.rs                   #   推箱子视图（5 页签 54 关+自定义关卡包、紧凑工具栏、死锁/提示条）
    └── draw.rs                      #   4 材质 Canvas 绘制（雕刻障碍木栓、自适应记忆翻牌、推箱子木作场景）
docs/
├── MASTER-SPEC.md                   # 主产品与设计规格（v0.3–v1.0 单一权威真相源）
├── design-collection.md             # 合辑增量架构设计
├── user-guide.md                    # 玩家指南
└── archive/                         # v0.3 之前归档历史设计文档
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
