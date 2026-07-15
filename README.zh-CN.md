# 益智木质拼图 Logic Wood Puzzle

[English](README.md) | 简体中文

基于 Rust + [iced](https://github.com/iced-rs/iced) 0.13 构建的桌面拼图游戏**合集**。三款游戏 —— 铺块拼图、记忆翻牌、推箱子 —— 共享同一套 meta 进度层、同一套手绘木质视觉系统、同一套四级提示系统。在主菜单 game-picker 中切换游戏。

## 截图

> TODO: 添加游戏截图（主菜单合集首页 + 一款游戏画面）。通过本地 release 构建截图后内嵌或放 `assets/`。

## 游戏

### 铺块拼图（Tiling Puzzle）
旗舰游戏。将 19 块、10 种形状的木质积木拖拽、旋转、翻转后填满 6×11 底盘。
- 三种模式：全盘挑战 (6×11)、阶梯闯关 (5 关：6×4 → 6×6 → 6×9 → 6×10 → 6×11)、自由拼图
- 创意拼图模式：5 种预设图案（机器人、小花、火箭、爱心、小屋）
- 首次启动教程：5 步新手引导
- 内置回溯求解器（位图优化，大底盘秒解），支持完整解法动画
- 鼠标拖拽自动吸附网格，R 旋转 / F 翻转，右键移除，撤销/重做

### 记忆翻牌（Memory Match）
翻牌配对拼图 —— 合集第二款游戏。
- 四个难度：Beginner (4×3)、Easy (4×4)、Medium (6×4)、Hard (6×5)

### 推箱子（Sokoban）
顺序推动拼图 —— 合集第三款游戏。
- 12 个手作关卡（XSB 解析器、BFS 最优解求解、死锁检测）
- 点击移动或键盘控制，撤销/重做/重置

### 数独（Sudoku，规划中）
已在 `GameKind` 枚举（`src/core/kinds.rs`）中声明，但**尚未实现**，预留给未来版本。

## Meta 层
跨游戏的进度层（spec：`docs/meta-layer-spec.md`，LOG-9），所有游戏共享：
- **经济系统**：金币、星星、经验、玩家等级
- **每日签到**奖励
- **区域渐进解锁**：世界地图随档案成长解锁新关卡/区域
- **成就**
- **难度档位**：Sprout（萌新）/ Artisan（匠人）/ Master（大师）—— 驱动收益倍率与提示可用性（Master 禁用 L3/L4）

## 提示系统（四级，LOG-8）
统一的四级提示契约（`HintProvider` trait，`src/core/hint.rs`），每款游戏各自实现：
- **L1 nudge（轻推）**—— 高亮最受约束的区域（廉价启发式，不调用求解器）
- **L2 direction（方向）**—— 揭示下一步关注点（如积木类型），不给出位置
- **L3 exact（精确）**—— 揭示下一个精确落子（从**当前**状态重新求解）
- **L4 auto-solve（自动求解）**—— 播放完整解法序列（始终 0★）

提示从玩家当前所在状态重新求解，而非原始关卡。死局会被检测并上报。

## 视觉系统
手绘**木质美学**（LOG-6/LOG-36，spec：`docs/visual-system.md`）。取代了早期的 Liquid Glass 皮肤。
- 单一光源（左上方，315°）：斜面木质积木，高光/阴影方向一致
- 木纹渐变与纹理线（暖纹 + 暗纹）、节疤、投影 —— 全部 canvas 程序化绘制，无外部图片资源
- **色盲安全纹理签名**（`TextureSig`）：11 种积木类型各有成对不同的「木纹方向 + 节疤数 + 缺口标记」组合，不依赖色相即可区分所有类型
- **三阶段胜利动画**（LOG-35）

## 操作说明（铺块拼图）

| 操作 | 方式 |
|------|------|
| 放置积木 | 从右侧托盘拖拽到底盘 |
| 旋转积木 | 按 R 键（拖拽中或悬停在底盘积木上） |
| 翻转积木 | 按 F 键（拖拽中或悬停在底盘积木上） |
| 移除积木 | 右键点击底盘上的积木 |
| 拾取积木 | 左键点击底盘上的积木 |
| 撤销 | Ctrl+Z (macOS: Cmd+Z) |
| 重做 | Ctrl+Shift+Z (macOS: Cmd+Shift+Z) |
| 帮助面板 | 按 H 键 |

其余功能：计时器与每模式最佳成绩记录（本地持久化）、音效反馈（rodio 程序合成，可开关）、积木计数器（已放置/剩余 + 面积）、难度统计（尝试次数、提示使用次数）、可折叠设置面板、中英文切换（无 CJK 字体时自动英文）、30 分钟休息提醒、游戏状态持久化（退出时自动保存，主菜单可继续）。

## 积木配置（铺块拼图）

19 块积木，10 种形状 + 1 补位，总面积 66 格 = 6×11：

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

每种类型还有独立的 `TextureSig`（木纹 + 节疤 + 缺口）用于色盲无障碍。

## 构建与运行

### 环境要求

- Rust 1.75+（推荐 stable）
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
```

**253 个测试**全过 —— 含单元测试、属性测试（[proptest](https://github.com/proptest-rs/proptest)）、跨平台矩阵、meta 层经济回归套件、跨游戏胜利条件集成测试。

## 项目结构

```
src/
├── main.rs              # 应用入口，字体加载，game-picker + meta 接线
├── core/                # 跨游戏共享的类型
│   ├── mod.rs           #   模块根 + re-export
│   ├── kinds.rs         #   GameKind 枚举（Tiling/Memory/Sudoku/Sokoban）
│   ├── traits.rs        #   Game + GamePlugin trait（插件架构）
│   ├── hint.rs          #   HintProvider trait —— 四级提示契约（LOG-8）
│   ├── difficulty.rs    #   DifficultyScorer 难度评分器（LOG-7）
│   ├── progression.rs   #   Tier, HintLevel, CompletionReport, ProgressionSink
│   └── language.rs      #   Language 枚举
├── games/               # 每款游戏一个子模块
│   ├── mod.rs           #   模块根 + 跨游戏胜利集成测试
│   ├── tiling/          #   铺块拼图（block/board/solver/state/hint…）
│   ├── memory/          #   记忆翻牌（状态机）
│   └── sokoban/         #   推箱子（state/input/level/i18n/persistence）
├── meta/                # 跨游戏 meta 层（LOG-9）
│   ├── mod.rs           #   模块根 + 回归套件
│   ├── state.rs         #   MetaState —— 金币/星星/经验/等级/签到/地图
│   ├── profile.rs       #   持久化玩家档案
│   ├── registry.rs      #   GamePlugin 注册表（game-picker 真相源）
│   ├── map.rs           #   区域渐进解锁世界地图
│   ├── regression.rs    #   经济回归测试（LOG-30）
│   └── region_unlock_regression.rs  # 区域解锁集成测试（LOG-34）
├── sound.rs             # 音效反馈（rodio 程序合成）
└── ui/
    ├── mod.rs           # iced 应用框架、视图布局、工具栏、game-picker
    └── draw.rs          # Canvas 绘制（木质视觉系统、分层提示）
docs/
├── product-spec.md          # 产品说明书
├── requirements.md          # 需求文档
├── design.md                # 设计文档
├── meta-layer-spec.md       # meta 进度层 spec（LOG-9）
├── visual-system.md         # 木质视觉系统主 spec（LOG-6）
└── visual-tiling-reskin.md  # 铺块拼图重皮 spec（LOG-6）
```

## 技术栈

- **语言**：Rust
- **GUI**：[iced](https://github.com/iced-rs/iced) 0.13（Elm Architecture）
- **渲染**：iced Canvas widget（程序化木质纹理，无图片资源）
- **音频**：[rodio](https://github.com/RustAudio/rodio) 0.19（程序合成正弦波，无外部音频文件）
- **测试**：[proptest](https://github.com/proptest-rs/proptest)（属性测试）+ 集成/回归套件
- **架构**：Model-View-Update (Elm) + GamePlugin 注册表

## 许可证

[MIT](LICENSE)
