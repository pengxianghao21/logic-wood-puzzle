# 益智木质拼图 Logic Wood Puzzle

[English](README.md) | 简体中文

一款基于 Rust + [iced](https://github.com/iced-rs/iced) 框架的桌面拼图游戏。玩家需要将 19 块不同形状的彩色积木拖拽、旋转、翻转后填满 6x11 的矩形底盘。

## 截图

> TODO: 添加游戏截图

## 功能

- 三种游戏模式：全盘挑战 (6x11)、阶梯闯关 (5 关：6x4 -> 6x6 -> 6x9 -> 6x10 -> 6x11)、自由拼图
- 创意拼图模式：5 种预设图案（机器人、小花、火箭、爱心、小屋）
- 首次启动教程：5 步新手引导
- 鼠标拖拽放置积木，自动吸附网格
- 键盘 R/F 旋转和翻转积木（拖拽中或悬停在已放置积木上）
- 右键移除已放置的积木
- 撤销/重做 (Ctrl+Z / Ctrl+Shift+Z)
- 分层提示系统：区域高亮 → 积木类型 → 确切位置（渐进式揭示）
- 内置求解器：展示完整解法动画（位图优化，大底盘秒解）
- 计时器和每模式最佳成绩记录（持久化到本地）
- 合集 meta 进度：每关星级（1–3★：达标 / par 步数 / 零提示；自动求解=0★）、木屑提示货币（L2 扣 1 / L3 扣 3，首次 3★ 奖木屑）、渐进解锁（完成 Tiling Lv3 或 Memory 入门后解锁 Sokoban）
- 音效反馈：放置成功、放置失败、胜利（可开关）
- 积木计数器：已放置/剩余数量和面积
- 难度统计：尝试次数、提示使用次数
- 精简工具栏（撤销/重做/提示/设置），次要功能收入可折叠设置面板
- 快捷键帮助面板 (H 键)
- 游戏状态持久化：退出时自动保存，主菜单可继续
- 中英文切换（无 CJK 字体时自动英文）
- 30 分钟游戏时长休息提醒
- 放置成功微弹动画、胜利庆祝粒子效果
- Liquid Glass 风格 UI（半透明毛玻璃面板、渐变背景、立体积木）

## 积木配置

19 块积木，10 种形状，总面积 66 格 = 6x11：

| 编号 | 形状 | 面积 | 数量 | 颜色 |
|------|------|------|------|------|
| A | I-3 长条 | 3 | 2 | 红色 |
| B | I-4 长条 | 4 | 2 | 橙色 |
| C | O 方块 | 4 | 2 | 黄色 |
| D | 小 L 型 | 3 | 4 | 绿色 |
| E | 大 L 型 | 4 | 2 | 青色 |
| F | T 型 | 4 | 1 | 蓝色 |
| G | Z 型 | 4 | 1 | 紫色 |
| H | 小凸型 | 4 | 2 | 粉色 |
| I | I-2 短条 | 2 | 1 | 原木色 |
| J | U 型 | 5 | 1 | 深蓝 |
| - | 单格补位 | 1 | 1 | 白色 |

## 构建与运行

### 环境要求

- Rust 1.75+ (推荐 stable)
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

29 个测试（16 单元测试 + 13 属性测试），使用 [proptest](https://github.com/proptest-rs/proptest) 进行属性测试。

## 操作说明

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

## 项目结构

```
src/
├── main.rs        # 应用入口，字体加载，教程检查
├── block.rs       # 积木形状定义、旋转翻转变换
├── board.rs       # 底盘网格管理、放置验证、胜利检测
├── game/
│   ├── mod.rs         # 游戏状态结构体、枚举 (GameMode, GamePhase, TutorialStep)
│   ├── state.rs       # 核心方法（开始游戏、撤销/重做、计时器、提示）
│   ├── i18n.rs        # 类型安全的 i18n，I18nKey 枚举（中英文）
│   ├── persistence.rs # 存档/读档、最佳成绩（JSON）
│   ├── creative.rs    # 创意模式图案（机器人、小花等）
│   └── animation.rs   # 动画/拖拽状态类型（粒子、撤销动作）
├── solver.rs      # 回溯求解算法（位图优化）
├── sound.rs       # 音效反馈（rodio 程序合成）
└── ui/
    ├── mod.rs     # iced 应用框架、视图布局、工具栏
    ├── draw.rs    # Canvas 绘制（Liquid Glass 风格、分层提示）
    └── event.rs   # Canvas 事件处理（鼠标、键盘）
docs/
├── product-spec.md    # 产品说明书
├── requirements.md    # 需求文档
└── design.md          # 设计文档
```

## 技术栈

- **语言**: Rust
- **GUI**: [iced](https://github.com/iced-rs/iced) 0.13 (Elm Architecture)
- **渲染**: iced Canvas widget
- **音频**: [rodio](https://github.com/RustAudio/rodio) 0.19 (程序合成正弦波)
- **测试**: [proptest](https://github.com/proptest-rs/proptest) (属性测试)
- **架构**: Model-View-Update (Elm Architecture)

## 许可证

[MIT](LICENSE)
