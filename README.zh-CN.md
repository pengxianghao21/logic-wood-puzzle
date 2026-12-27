# 益智木质拼图 Logic Wood Puzzle (`v1.0.0`)

[English](README.md) | 简体中文

> **正式版 `v1.0.0`** · 跨平台桌面端（macOS / Windows / Linux）& 离线零安装 Web/WASM 试玩 · `507` 桌面测试 + `11` WASM 测试全通过

## 系统概览

基于 Rust + [iced](https://github.com/iced-rs/iced) 0.13 构建的**阳光手作益智木盒（Sunlit Craft Workshop）**桌面拼图游戏**合集**。四款可玩木质游戏 —— **木块拼图**、**记忆翻牌**、**推箱子**与**木刻数独** —— 共享同一套程序化木质 + SVG 视觉系统（4 款实装工艺桌面材质）、统一的跨游戏工艺 Meta 进度层（`ProgressionSink`：免费 L1–L4 渐进提示 / 工坊印章册 / 三页签**工坊收藏册** / 桌面材质里程碑解锁 / 真实通关仪式）以及分档位挑战规则（`Sprout` / `Artisan` / `Master`）。

运行时，crate 入口（`src/main.rs`）探测并加载系统 CJK 字体（将识别到的字体族同步至 `src/ui`）、按当前 `DesktopMaterial` 生成定制 `iced::Theme`、构建 `MetaState`（加载持久化档案、记录、`WorldMap::workshop_v05()` 与 `settings.json`，无 CJK 字体时自动回退英文）、将全部**四款**游戏插件（`TilingPlugin`、`MemoryPlugin`、`SokobanPlugin`、`SudokuPlugin`）注册到注册表，并以 Elm 架构（`update` / `view` / `subscription`）启动 `PuzzleApp`（`src/ui`）。全部四款可玩游戏均已实现**跨游戏 `crate::core` Trait 完全对齐**（`GamePlugin`、`Game`、`HintProvider`、`DifficultyScorer`），且 `src/games/` 下**零 `crate::ui` 反向依赖**。`PuzzleApp` 将各游戏自有输入（`TilingInput`、`MemoryInput`、`SokobanMessage`、`SudokuInput`）翻译为壳层消息，将跨游戏进度与原子 JSON 持久化委托给 `src/meta`，将铺块回溯求解卸载到 Tokio 阻塞线程池（带可取消令牌），并通过单个懒启动常驻音频线程解码 7 份内嵌木质 Foley WAV (`assets/audio/`)（`src/sound.rs`）。

```mermaid
flowchart LR
    Main["src/main.rs (CLI 与 iced 启动)"] --> UI["src/ui (按界面拆分的 PuzzleApp、工坊收藏册与 Canvas 绘制)"]
    UI -->|同步更新与 Game::handle_event| Games["src/games (tiling, memory, sokoban, sudoku — 零 crate::ui 导入)"]
    UI -->|同步进度、设置与记录| Meta["src/meta (MetaState, Profile, Settings, WorldMap v0.5, Registry)"]
    UI -->|trait 与纯规则| Core["src/core (GamePlugin, Game, HintProvider, DifficultyScorer, progression)"]
    Games -->|trait 与纯规则| Core
    Meta -->|ProgressionSink 与规则| Core
    UI -->|异步 tokio::task::spawn_blocking| Solver["src/games/tiling/solver.rs (Solver + CancelFlag)"]
    UI -->|sound::play| Sound["src/sound.rs (常驻工作线程 + 7 份内嵌 Foley WAV)"]
    Meta -->|原子 JSON 读写与隔离| Store["OS data_dir/logic-wood-puzzle/ (profile, settings, best_times, best_steps)"]
    Games -->|原子 JSON 与关卡包/蓝图读写| Save["OS data_dir/logic-wood-puzzle/ (save.json, packs/, blueprints/)"]
    UI -->|经 meta.data_dir 读写标记| Tut["OS data_dir/logic-wood-puzzle/tutorial_done"]
```

## 子目录与系统边界

- **应用源码（`src`）**：[`./src/README.md`](./src/README.md) — 二进制入口（`--smoke` 无头校验、CJK 字体探测、材质主题绑定、四款插件注册）与 7 份内嵌木质 Foley WAV 的懒启动常驻 `rodio` 音频线程（`sound.rs`）。
  - **核心抽象（`src/core`）**：[`./src/core/README.md`](./src/core/README.md) — 跨游戏 trait（`GamePlugin`、`Game`、`HintProvider`、`DifficultyScorer`、`ProgressionSink`）、核心枚举（`GameKind`、`Language`、`HintLevel`、`Tier`）及纯星级/提示/死锁规则计算。
  - **游戏插件（`src/games`）**：[`./src/games/README.md`](./src/games/README.md) — 四款可玩游戏子模块（全量 `GamePlugin` / `Game` / `HintProvider` / `DifficultyScorer` 对齐、零 `crate::ui` 反向依赖）与跨游戏胜利集成测试：
    - **木块拼图（`src/games/tiling`）**：[`./src/games/tiling/README.md`](./src/games/tiling/README.md) — 11 种类型 / 19 块积木、`6×12` 底层网格与永久障碍格（`Board.blocked`）、24 关 4 章带障碍阶梯棋盘（`stages.rs`）、26 款 5 分类创意剪影蓝图（`creative.rs`）、**剪影蓝图编辑器**（`blueprint_io.rs`：交互式 6×11 网格、有界精确可解性校验、版本化 JSON 导出/导入与自定义蓝图拼摆）、本地确定性每日种子（`daily.rs`，零断签惩罚）、带对称剪枝的可取消位图 DFS 求解器、约束分析 L1–L2 + 求解器 L3–L4 提示（`TilingHintProvider`）、`TilingDifficultyScorer`、解耦输入 `TilingInput`、i18n 与原子版本化存档。
    - **记忆翻牌（`src/games/memory`）**：[`./src/games/memory/README.md`](./src/games/memory/README.md) — 4 难度翻牌状态机、高位 LCG 洗牌、单人模式 + 本地双人同屏（`MemoryPlayMode`、`PlayerTurn`、配对奖励回合、P1/P2 计分与胜者仪式）、15 款木刻自然图腾、预览/失配计时器、`core::Game` 自适应布局与点击命中（`MemoryInput`）、`MemoryHintProvider`（L1–L4）、`MemoryDifficultyScorer`，以及供统一星级使用的 `max_hint_used()`。
    - **推箱子（`src/games/sokoban`）**：[`./src/games/sokoban/README.md`](./src/games/sokoban/README.md) — XSB 解析器（校验箱子数 == 目标数）、54 关 4 章手工关卡（Intro 12 / Beginner 14 / Intermediate 14 / Advanced 14）与懒计算 BFS 最优步数、外置 `.xsb`/`.txt`/`.json` 关卡包与内置 4 关 `assets/packs/workshop_bonus.xsb`（`pack.rs`）、推箱/撤销/重做、循环安全的双箱 / 2×2 冻结死锁检测、有界 BFS `SokobanHintProvider`（L1–L4）、`SokobanDifficultyScorer`、键盘/点击 `SokobanMessage`、i18n 与最佳步数辅助。
    - **木刻数独（`src/games/sudoku`）**：[`./src/games/sudoku/README.md`](./src/games/sudoku/README.md) — 4×4 启蒙（`2×2` 宫）/ 6×6 进阶（`2×3` 宫）/ 9×9 经典（`3×3` 宫）共 18 关唯一解谜题（`level.rs`）、栈定位图 + MRV 求解器（`0.28ms`，`solver.rs`）、自动同步剪枝的草稿笔记、无损撤销/重做、实时冲突检测、`SudokuHintProvider`（L1–L4 + `DeadEnd`）、`SudokuDifficultyScorer`、居中自适应 `SudokuInput` 与零豆腐块双语 `SudokuI18n`。
  - **Meta 层（`src/meta`）**：[`./src/meta/README.md`](./src/meta/README.md) — `MetaState`（`ProgressionSink`）、工坊印章册与材质里程碑解锁的原子持久化玩家档案（含 `.corrupt` 隔离）、持久化用户设置 `Settings`（`settings.json`：`language`、`sound_enabled`、`tier`、`theme`、`material: DesktopMaterial`，原子写入 + `.corrupt` 隔离）、全量填充的 4 区域 `WorldMap::workshop_v05()`（56 关覆盖全部 4 款游戏，零占位空区）与 `Registry`。
  - **UI 壳层与画布渲染（`src/ui`）**：[`./src/ui/README.md`](./src/ui/README.md) — 按界面拆分的 `PuzzleApp`（`mod.rs`、`theme.rs`、`svg_assets.rs`、`home.rs`、`meta_hud.rs`、`collection.rs`、`tiling.rs`、`memory.rs`、`sokoban.rs`、`sudoku.rs`、`draw.rs`；102 变体 `Message`、4 款实装工艺桌面材质与定制木质 `text_input_style_mat`、31 枚定制 SVG、4 卡木盒首页、三页签**工坊收藏册**（每页签独立 `scrollable::Id` 滚动隔离）、铺块 24 关/26 蓝图/每日种子/**剪影蓝图编辑器**、记忆翻牌单人+双人轮次木牌、推箱子 5 页签 54 关+自定义关卡包、**木刻数独**三档选关与实体木质数字键、零豆腐块字形约束、后台求解器生命周期）。
- **Web/WASM 浏览器试玩（`web`）**：[`./web/README.md`](./web/README.md) — 完全离线、零外部 CDN 的零安装浏览器试玩 Demo，由独立零依赖纯 Rust `wasm32-unknown-unknown` 引擎驱动（`web/wasm/`，`32.09 KiB` gzipped WASM / `59.26 KiB` 核心壳+WASM gzipped / `165.25 KiB` 含 32 SVG 与 7 WAV 全量包，完整支持 4 款游戏与 4 种工艺桌面材质）。
- **构建、打包与签名管线（`scripts` / `packaging` / `.github/workflows`）**：[`./scripts/README.md`](./scripts/README.md) 与 [`./docs/RELEASE-SIGNING.md`](./docs/RELEASE-SIGNING.md) — 跨平台 `v1.0.0` 发版基础设施：macOS `.app` 与签名/公证 `.dmg`（`build-macos-app.sh`、`package-macos-dmg.sh`、`Info.plist.template`、`packaging/macos/entitlements.plist`）、Windows 静态 CRT NSIS/WiX 安装包与双后端 Authenticode 签名（`packaging/windows/installer.nsi`、`packaging/windows/logic-wood-puzzle.wxs`、`scripts/sign-windows.ps1`、`assets/icon.ico`）、Linux `.deb`（6 档 hicolor PNG + `Recommends: fonts-noto-cjk`）/ AppImage（`build-linux-appimage.sh` 固定 `linuxdeploy` SHA-256）/ `.rpm`（`fpm` 转换），以及 Web/WASM 构建脚本（`build-web-demo.sh`）。

## 验证命令

- 桌面端单元测试与集成测试：`cargo test`（共 **`507`** 个测试，`0` 失败、`0` 忽略）
- WASM 引擎单元测试：`cargo test --manifest-path web/wasm/Cargo.toml`（共 **`11`** 个测试，`0` 失败、`0` 忽略）
- Release 求解性能预算：`cargo test --release -- perf_under_100ms_release`（实测 `0.02s`，远低于 `< 100ms` 预算；木刻数独 MRV 求解器耗时 `0.28ms`）
- 代码检查、格式与脚本校验：`cargo clippy --all-targets -- -D warnings` + `cargo clippy --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown -- -D warnings`（`0` 警告）、`cargo fmt -- --check`、`bash -n scripts/*.sh`

## 截图

| 合集首页 (日光工坊·四卡) | 合集首页 (深胡桃夜间) | 工坊收藏册 (印章地图) |
|:-:|:-:|:-:|
| ![合集首页](assets/screenshots/home.png) | ![合集首页 (Walnut)](assets/screenshots/home_walnut.png) | ![工坊收藏册](assets/screenshots/collection.png) |
| **木块拼图（Tiling Puzzle）** | **记忆翻牌（Memory Match）** | **推箱仓库（Sokoban）** |
| ![木块拼图](assets/screenshots/tiling.png) | ![记忆翻牌](assets/screenshots/memory.png) | ![推箱仓库](assets/screenshots/sokoban.png) |
| **木刻数独（9×9 经典）** | **Web / WASM 浏览器试玩 (v1.0)** | |
| ![木刻数独](assets/screenshots/sudoku.png) | ![Web WASM 试玩](assets/screenshots/web_demo.png) | |

## 游戏

### 木块拼图（Tiling Puzzle）
旗舰游戏。将 19 块、11 种类型（10 种形状 + 1 块单格补位）的木质积木拖拽、旋转、翻转后填满 6×11 底盘或异形带障碍棋盘（`Board.blocked`）。
- **24 关 4 章手工带障碍阶梯棋盘**（`stages.rs`：工坊入门 / 切角木框 / 木栓棋盘 / 大师剪影），另含全盘挑战 (6×11) 与自由拼图，展示每关已获星级与个人最佳用时
- **26 款 5 分类创意剪影蓝图**（`creative.rs`：自然 / 动物 / 建筑 / 载具 / 工坊），完成后触发庆祝动画（不计入 Meta 奖励）
- **剪影蓝图编辑器**（`blueprint_io.rs`，v0.5）：交互式 `6×11` 木质网格绘制、实时精确可解性验证（`verify_blueprint_exact_solvability`）、版本化 JSON 导出/导入（`<data_dir>/blueprints/<slug>.json`）、已保存蓝图管理与一键金色剪影拼摆（`start_custom_blueprint`）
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

### 木刻数独（Wood Sudoku）
温润木刻数字逻辑拼图 —— 合集第四款游戏，完整实现 `core::GamePlugin` / `Game` / `HintProvider` / `DifficultyScorer` Trait 对齐。
- **三档规模共 18 关唯一解谜题**：4×4 启蒙（`2×2` 宫，6 关）、6×6 进阶（`2×3` 宫，6 关）、9×9 经典（`3×3` 宫，6 关）
- **高速位图 + MRV 求解器（`0.28ms`）**：确保每关严格唯一解，并驱动基于当前残局的实时提示与死局/冲突检测
- **草稿笔记与实体木质操作**：可切换草稿模式（填数时自动清理同行/列/宫草稿）、无损撤销/重做、实时冲突高亮、键盘方向键与数字输入，以及屏幕底部实体木质数字键栏（`1..=dim` + `草稿` + `擦除`）
- **免费 L1–L4 提示与 `MetaDelta` 印章仪式**：渐进提示（`SudokuHintProvider`）与完整工坊印章/星级/材质解锁仪式及一键「下一关」

## 工坊收藏册与工艺 Meta（v1.0）
隐私优先、零 F2P 摩擦的跨游戏工艺 Meta 层（`ProgressionSink::complete_level`、免费渐进提示、工坊印章册、统一 0–3★ 记录、萌新/匠人/大师档位与 `settings.json` 持久化）已完整接入全部四款游戏，并由全屏**工坊收藏册（Workshop Collection Book）**直观呈现：
- **页签 1 — 印章地图（`StampMap`）**：正式渲染 `WorldMap::workshop_v05()` 全部 4 个工艺区域（**萌芽木坊** 12 关 / **匠心山谷** 16 关 / **大师工坊** 16 关 / **典藏秘境** 12 关，共 **56 关**覆盖四款游戏），展示印章徽章、星级进度、纯工艺星级解锁条件，支持一键直达任意已开放关卡。
- **页签 2 — 桌面材质（`Materials`）**：2×2 工艺画廊展示全部 4 款桌面皮肤（`SunlitBirch`、`WarmWalnut`、6 印章解锁 `SageFelt`、12 印章解锁 `HoneyCedar`），附三色色板条与一键换肤（持久化至 `settings.json`）。
- **页签 3 — 木刻图腾（`Totems`）**：5×3 展柜完整陈列全部 **15 枚木刻自然图腾 SVG**、双语工艺铭文与关联记忆翻牌通关印章的 `已收录` 徽章。

## 提示系统与跨游戏 Trait 全对齐（LOG-8 + v1.0）
全部四款可玩游戏均已实现 `crate::core::GamePlugin`、`crate::core::Game`、`crate::core::HintProvider`（L1–L4）与 `crate::core::DifficultyScorer`，且 `src/games/` 零 `crate::ui` 反向依赖。四款游戏统一提供**免费**分档位提示（`hint_cost == 0`，仅 `Tier::Master` 禁用 L3/L4 作为无剧透自律挑战），通关统一按 `star_from_hint_max` 结算星级：
- **木块拼图**（`TilingHintProvider`）：
  - **L1 nudge（轻推）**—— 高亮最受约束的区域（廉价启发式，不调用求解器）
  - **L2 direction（方向）**—— 在托盘中高亮下一步应关注的积木类型，不给出底盘位置
  - **L3 exact（精确）**—— 揭示下一个精确落子（从**当前**状态异步重新求解）
  - **L4 auto-solve（自动求解）**—— 播放完整解法序列（始终 0★，不刷新 `best_times`）
- **记忆翻牌**（`MemoryHintProvider`，受每难度 `hint_limit()` 上限约束）：
  - **L1** 闪烁一对未配对区域，**L2** 金框翻看目标牌面，**L3** 直接配对一组，**L4** 完成剩余配对（0★，大师档禁用）。
- **推箱子**（`SokobanHintProvider`，带无损冻结死锁剪枝的有界 BFS）：
  - **L1** 蜜金外框高亮最短路径上下一步要推的箱子，**L2** 在箱子上叠加推动方向箭头，**L3** 鼠尾草绿高亮角色精确下一步移动与方向箭头，**L4（`单步解法`）** 沿最短路径自动执行一步（0★，不刷新 `best_steps`，大师档禁用）。
- **木刻数独**（`SudokuHintProvider`，基于当前盘面的位图 + MRV 求解器）：
  - **L1** 高亮最受约束（MRV）的空格，**L2** 显示该格所有合法候选数字，**L3** 在画布上叠加该格精确数字提示，**L4（`单步解法`）** 沿 MRV 序列自动填入一格（0★，不刷新 `best_times`，大师档禁用），盘面冲突或无解时温和上报 `DeadEnd`。

铺块、推箱子与木刻数独提示均从玩家当前局面实时重新求解，死局会被检测并温和上报。

## 视觉系统与工艺桌面材质（v1.0）
手绘**阳光手作益智木盒（Sunlit Craft Workshop）**美学（主规格：[`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md)），内置 **4 款实装工艺桌面材质**，可通过首页「材质」切换器或工坊收藏册一键换肤并持久化至 `settings.json`：
- **`SunlitBirch`（日光原木）**（默认浅色）与 **`WarmWalnut`（深胡桃夜色）** — 开箱即用
- **`SageFelt`（鼠尾草毛毡）**（累计 **6 枚工坊印章**自动解锁）与 **`HoneyCedar`（蜂蜜雪松）**（累计 **12 枚工坊印章**自动解锁）
- 配套 **31 枚定制 SVG 素材**（`assets/svg/`，含 `game_sudoku.svg`）、7 份真实木质 Foley WAV（`assets/audio/`）、定制木质 `text_input_style_mat`（0 个默认 iced 蓝色控件）与专属 `1024×1024` 方形木牌应用图标（`assets/icon.svg` → 标准 10 尺寸 `assets/logo.icns`）。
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

其余功能：计时器与每模式最佳成绩记录（原子持久化）、用户设置持久化（`settings.json`：语言、音效开关、难度档位、主题与桌面材质，原子写入 + `.corrupt` 隔离）、音效反馈（常驻线程 `rodio` 解码 7 份内嵌木质 Foley WAV，可开关）、积木计数器（已放置/剩余 + 面积）、难度统计（尝试次数、提示使用次数）、可折叠设置面板、中英文切换（无 CJK 字体时自动锁定英文）、跨局 30 分钟休息提醒、铺块状态持久化（点击「新游戏」离开未胜利局时自动原子保存 `save.json`，可在合集首页或选模式页继续；读档后单次消费并删除）。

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

### Web / WASM 零安装浏览器试玩

无需安装桌面客户端，在任意现代浏览器中纯离线试玩全部 4 款木质游戏（详情见 [`web/README.md`](./web/README.md)）：

```bash
rustup target add wasm32-unknown-unknown
./scripts/build-web-demo.sh
python3 -m http.server -d web/dist 8080
```

- 独立零依赖纯 Rust `wasm32-unknown-unknown` 引擎（`web/wasm/`）：`logic_wood_wasm.wasm` gzip 后仅 **`32.09 KiB`**（原始 `80.70 KiB`），核心壳层 + WASM gzip 后 **`59.26 KiB`**，含 32 枚 SVG 与 7 份木质 Foley WAV 的完整离线包 **`165.25 KiB`**，零外部 URL / CDN 请求。

### 跨平台打包与发版签名

完整的跨平台构建、代码签名、公证与静态站点部署手册见 [`docs/RELEASE-SIGNING.md`](./docs/RELEASE-SIGNING.md) 与 [`scripts/README.md`](./scripts/README.md)：

- **macOS（`.app` & `.dmg`）**：`./scripts/package-macos-dmg.sh --dry-run`（本地 ad-hoc 验签 + 只读挂载 `--smoke`；CI 在 `v*` 标签且配置 Apple Secrets 时自动执行 Hardened Runtime 签名、`notarytool` 公证与 `stapler` 装订）。
- **Windows（NSIS / WiX v4 MSI & 便携 `.zip`）**：静态链接 MSVC CRT（`+crt-static`），配套 `assets/icon.ico`、`packaging/windows/installer.nsi` 与 `packaging/windows/logic-wood-puzzle.wxs`（升级与卸载均保留 `%APPDATA%\logic-wood-puzzle`），通过 `scripts/sign-windows.ps1` 支持 `signtool.exe` 与 Azure Trusted Signing 双后端签名（含 `-DryRun`）。
- **Linux（`.deb` / AppImage / `.rpm`）**：`cargo deb`（打包 `assets/icons/hicolor/` 6 档 PNG + 矢量 SVG + `.desktop`，声明 `Recommends: fonts-noto-cjk` 且无 CJK 字体时自动回退英文）、`./scripts/build-linux-appimage.sh`（锁定 `linuxdeploy` SHA-256）及 CI `fpm` 转换 `.rpm`。

## 测试

```bash
cargo test
cargo test --release -- perf_under_100ms_release
cargo test --manifest-path web/wasm/Cargo.toml
cargo clippy --all-targets -- -D warnings
cargo clippy --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown -- -D warnings
bash -n scripts/*.sh
```

**507 个桌面测试** + **11 个 WASM 引擎测试**全过（`0` 失败、`0` 忽略、三平台桌面 + `wasm32` CI 矩阵 `0` clippy 警告；`perf_under_100ms_release` 实测 `0.02s`）—— 含单元测试、属性测试（[proptest](https://github.com/proptest-rs/proptest)）、四款游戏 Trait 全对齐测试、铺块 24 关/26 蓝图/每日种子/剪影蓝图编辑器 JSON 与求解测试、推箱子 54 关与外置关卡包解析测试、记忆翻牌双人同屏测试、木刻数独 4×4/6×6/9×9 唯一解与 MRV 求解/提示测试、4 区域 `WorldMap::workshop_v05()` 与工坊收藏册（含三页签独立 `scrollable::Id` 滚动隔离）测试、桌面材质解锁与持久化测试、纯 Rust WASM 引擎求解/死锁/FFI 测试、画布绘制与输入测试、档案与设置持久化及音频测试、meta 层回归套件、跨游戏胜利条件及 UI / 零豆腐块字形集成测试。

## 项目结构

```text
assets/
├── audio/                           # 7 份内嵌木质 Foley WAV 音效
├── icons/hicolor/                   # 6 档 Linux hicolor PNG 应用图标（16/32/48/128/256/512）
├── packs/                           # 内置外置格式推箱子关卡包
│   └── workshop_bonus.xsb           #   4 关 Workshop Bonus 扩展包 (.xsb)
├── svg/                             # 31 枚定制 SVG（4 枚木盒卡片含 game_sudoku.svg、12 枚顶栏图标、15 枚木刻图腾）
├── icon.ico                         # 多分辨率 Windows 应用与安装器图标
├── icon.svg                         # 专属 1024×1024 方形木牌应用图标源文件
├── logo.svg                         # 矢量品牌图（保留用于 README / 横幅）
├── logo.icns                        # 标准 10 尺寸 macOS 应用图标包
├── logic-wood-puzzle.desktop        # Linux FreeDesktop 桌面入口（4 款游戏 + StartupWMClass）
└── screenshots/                     # 已验证的 release 实机与浏览器截图
    ├── home.png                     #   合集首页 (日光桦木四卡 + 收藏册入口)
    ├── home_walnut.png              #   合集首页 (深胡桃夜色)
    ├── collection.png               #   工坊收藏册 (4 区域印章地图)
    ├── tiling.png                   #   木块拼图 (Rotate/Flip buttons & 19-block tray)
    ├── memory.png                   #   记忆翻牌 (15 carved wooden nature totems)
    ├── sokoban.png                  #   推箱仓库 (carved wooden puppet & single-line toolbar)
    ├── sudoku.png                   #   木刻数独 (深胡桃 9×9 经典)
    └── web_demo.png                 #   Web / WASM 零安装浏览器试玩 (Sunlit Craft Workshop)
packaging/
├── macos/
│   └── entitlements.plist           # macOS 最小 Hardened Runtime 权限配置 (<dict/>)
└── windows/
    ├── installer.nsi                # Windows NSIS 安装脚本（保留 %APPDATA%\logic-wood-puzzle）
    └── logic-wood-puzzle.wxs        # Windows WiX v4 MSI 定义（固定 UpgradeCode）
scripts/
├── README.md                        # 构建、打包与签名脚本契约文档
├── build-macos-app.sh               # macOS .app 打包脚本（单架构/通用、10 尺寸 .icns、注入版本号）
├── package-macos-dmg.sh             # macOS DMG 打包、codesign/notarytool/stapler 与 --dry-run 校验
├── Info.plist.template              # macOS bundle 属性清单模板 (v1.0.0)
├── sign-windows.ps1                 # Windows Authenticode 双后端签名脚本 (signtool & Trusted Signing)
├── build-linux-appimage.sh          # Linux AppImage 打包（锁定 linuxdeploy SHA-256 + 隔离 --smoke）
└── build-web-demo.sh                # Web/WASM 离线构建与体积预算门禁脚本
web/
├── README.md                        # Web/WASM 架构决策、产物体积预算与本地预览指南
├── index.html                       # 离线 Sunlit Craft Workshop 浏览器页面壳层
├── style.css                        # 4 款工艺桌面材质 Web 调色板与样式
├── app.js                           # 浏览器交互与 WASM C-ABI 胶水层（零外部 URL）
├── .gitignore                       # 忽略 dist/、wasm/target/、wasm/Cargo.lock
└── wasm/                            # 独立零依赖 Rust wasm32-unknown-unknown 引擎工作区
    ├── Cargo.toml                   #   独立 [workspace] 配置（opt-level="z"、LTO、strip）
    └── src/lib.rs                   #   4 款游戏求解器、死锁检测、C-ABI 导出与 11 个单测
src/
├── main.rs                          # 应用入口、--smoke、字体加载、材质主题、四款插件注册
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
│   ├── tiling/                      #   木块拼图（animation/block/blueprint_io/board/creative/daily/difficulty/hint/i18n/input/mod/persistence/solver/stages/state）
│   ├── memory/                      #   记忆翻牌（difficulty/hint/input/mod/state —— 单人 + 双人同屏）
│   ├── sokoban/                     #   推箱子（difficulty/hint/i18n/input/level/mod/pack/persistence/state —— 54 关 + 外置关卡包）
│   └── sudoku/                      #   木刻数独（board/difficulty/hint/i18n/input/level/mod/solver/state —— 4×4/6×6/9×9 共 18 关唯一解）
├── meta/                            # 跨游戏 meta 层与用户设置持久化（LOG-9）
│   ├── mod.rs                       #   模块根 + re-export（`MetaState`, `ThemeMode`, `DesktopMaterial`）
│   ├── state.rs                     #   MetaState —— 印章/星星/材质/WorldMap v0.5/设置/最佳记录
│   ├── profile.rs                   #   持久化玩家档案（工坊印章册、材质解锁、原子写入 + 损坏隔离）
│   ├── settings.rs                  #   持久化用户设置（`language`/`sound_enabled`/`tier`/`theme`/`material`）
│   ├── registry.rs                  #   GamePlugin 注册表（game-picker 真相源）
│   ├── map.rs                       #   WorldMap（`workshop_v05()` 4 区域 56 关 + 区域解锁辅助）
│   ├── regression.rs                #   工艺 Meta 回归测试
│   └── region_unlock_regression.rs  #   区域解锁集成测试
└── ui/                              # 按界面拆分的 Elm 壳层与程序化木质绘制
    ├── mod.rs                       #   PuzzleApp 根状态（102 变体 Message、分发、订阅、canvas::Program、共享样式）
    ├── theme.rs                     #   4 款桌面材质调色板（`SunlitBirch`/`WarmWalnut`/`SageFelt`/`HoneyCedar`）与按钮/输入框样式
    ├── svg_assets.rs                #   31 枚内嵌定制 SVG 资源 + 15 图腾双语 `TotemMeta`
    ├── home.rs                      #   四卡合集首页（纯本地化标题、材质切换器、收藏册入口、继续存档、顶层导航）
    ├── meta_hud.rs                  #   首页 Meta HUD、印章收藏册药丸、材质切换器、档位切换、持久化设置处理
    ├── collection.rs                #   三页签工坊收藏册（`StampMap`、`Materials`、15 图腾 `Totems`，独立页签滚动 ID 隔离）
    ├── tiling.rs                    #   铺块视图（24 关阶梯/26 创意蓝图/每日种子/剪影蓝图编辑器/游玩）、求解器生命周期
    ├── memory.rs                    #   记忆翻牌视图（单人 + 双人同屏轮次木牌与胜者仪式）、真实 dt 计时
    ├── sokoban.rs                   #   推箱子视图（5 页签 54 关+自定义关卡包、紧凑工具栏、死锁/提示条）
    ├── sudoku.rs                    #   木刻数独视图（三档 18 关选关、居中画布与木质数字键、提示、印章仪式）
    └── draw.rs                      #   4 材质 Canvas 绘制（雕刻障碍木栓、自定义蓝图轮廓、记忆翻牌、推箱子、木刻数独棋盘）
docs/
├── MASTER-SPEC.md                   # 主产品与设计规格（v0.3–v1.0 单一权威真相源）
├── RELEASE-SIGNING.md               # v1.0 跨平台打包、签名、公证与 Web 静态部署运维手册
├── design-collection.md             # 合辑增量架构设计
├── user-guide.md                    # 玩家指南
└── archive/                         # v0.3 之前归档历史设计文档
```

## 技术栈

- **语言**：Rust（`1.87+`）
- **桌面 GUI**：[iced](https://github.com/iced-rs/iced) 0.13（Elm Architecture，启用 `canvas`/`tokio`/`svg`，4 款定制工艺材质主题）
- **Web 试玩**：独立零依赖纯 Rust `wasm32-unknown-unknown` 引擎（`web/wasm/`，gzip 后 `32.09 KiB`）+ 离线 HTML/CSS/JS 壳层
- **渲染**：iced Canvas 程序化木质绘制 + 31 枚编译期嵌入定制 SVG（`assets/svg/`）
- **音频**：[rodio](https://github.com/RustAudio/rodio) 0.19（常驻线程解码 7 份编译期嵌入木质 Foley WAV）
- **测试**：[proptest](https://github.com/proptest-rs/proptest)（属性测试）+ 集成/回归套件（`507` 桌面 + `11` WASM 测试）
- **架构**：Model-View-Update (Elm) + 四游戏 `GamePlugin` 注册表

## 许可证

[MIT](LICENSE)
