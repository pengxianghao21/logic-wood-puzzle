# 逻辑木拼 · Logic Wood Puzzle

[English](README.md) | 简体中文

**一款温暖、纯离线、零广告的木质益智游戏合集 —— 把 4 款经典木盒逻辑游戏装进跨平台桌面端与零安装浏览器试玩版。不联网、不弹窗、不锁体力。**

> **[立即在线试玩（浏览器零安装 Web/WASM 版）→](https://pengxianghao21.github.io/logic-wood-puzzle/?lang=zh)** · **[下载桌面完整版 →](https://github.com/pengxianghao21/logic-wood-puzzle/releases)**

![逻辑木拼 — 日光手作工坊首页](assets/screenshots/home.png)

| 木块拼图 | 记忆翻牌 | 推箱仓库 | 木刻数独 |
|:-:|:-:|:-:|:-:|
| ![木块拼图](assets/screenshots/tiling.png) | ![记忆翻牌](assets/screenshots/memory.png) | ![推箱仓库](assets/screenshots/sokoban.png) | ![木刻数独](assets/screenshots/sudoku.png) |

### 为什么选它？

- **4 款完整木质游戏，120+ 手工关卡与挑战**：木块拼图（24 关障碍棋盘 + 26 款剪影蓝图 + 蓝图编辑器 + 每日一题）、记忆翻牌（单人 + 双人同屏）、推箱仓库（54 关 + 外部关卡包）、木刻数独（4×4 / 6×6 / 9×9）。
- **纯离线 · 零氪金 · 亲子友好**：零广告、零金币体力、零断签惩罚；全部游戏内置免费 4 级渐进提示、真实木块 Foley 音效、可撤销防误重置（`Shift+R`）与色盲安全木纹/缺口识别。
- **开箱即玩**：提供 macOS / Windows / Linux 原生安装包，也支持可「添加到主屏幕」真离线游玩的 PWA / 纯 Rust WebAssembly 浏览器试玩（核心壳层 + WASM gzip 后仅约 `70 KiB`，全资源包约 `197 KiB`，零外部 CDN）。

---

## 快速开始

### 方式一：打开浏览器立即在线试玩（零安装 · 离线 PWA）

直接访问 **[https://pengxianghao21.github.io/logic-wood-puzzle/?lang=zh](https://pengxianghao21.github.io/logic-wood-puzzle/?lang=zh)** —— 支持桌面与手机浏览器（iOS / Android / HarmonyOS），纯 Rust WebAssembly 本地运行；内置 Service Worker 完整缓存，支持**添加到主屏幕全屏离线游玩**（零追踪、零外部 CDN、按浏览器语言自动识别）。

### 方式二：下载桌面完整版（推荐完整体验）

前往 [GitHub Releases](https://github.com/pengxianghao21/logic-wood-puzzle/releases) 下载原生客户端，解锁全部 120+ 桌面关卡、剪影蓝图编辑器、外部推箱关卡包与本地持久化存档：

- **macOS**：`Logic-Wood-Puzzle-<version>-arm64.dmg`（或 `.app.zip`）
- **Windows**：`Logic-Wood-Puzzle-<version>-x86_64-setup.exe` 安装包，或免安装便携 `.zip`（静态链接 CRT，无需另装 VC++ 运行库）
- **Linux**：`.deb`（Ubuntu/Debian）、`.AppImage`（免安装）或 `.rpm`（Fedora/RHEL）

> **首次打开提示**：开源构建暂未购买付费商业签名证书。macOS 首次打开请右键应用选「打开」（或在 *系统设置 → 隐私与安全性* 中允许）；Windows 遇到 SmartScreen 提示时点击「更多信息 → 仍要运行」。

### 方式三：本地从源码运行

需要 **Rust 1.87+** 环境：

```bash
git clone https://github.com/pengxianghao21/logic-wood-puzzle.git
cd logic-wood-puzzle
cargo run --release
```

**Ubuntu / Debian Linux** 需先安装窗口与音频系统依赖：

```bash
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libvulkan-dev libasound2-dev
sudo apt install fonts-noto-cjk   # 可选；无中文字体时自动回退为英文界面
cargo run --release
```

如需在本地构建并预览 Web/WASM 试玩版：

```bash
rustup target add wasm32-unknown-unknown
./scripts/build-web-demo.sh
python3 -m http.server -d web/dist 8080
```

---

## 游戏与体验一览

### 四款木质益智游戏

| 游戏 | 玩法亮点 | 内容体量 |
|------|---------|---------|
| **木块拼图** | 「手中塑形，再落盘面」预览操作台、拖拽 + 点选双模式与实体格磁吸落槽、同块无缝融合与清晰木缝、内置 `0.02s` 回溯求解器、本地每日种子，以及支持可解性验证与 JSON 导出/导入的 6×11 **剪影蓝图编辑器** | 24 关阶梯障碍 · 26 款创意蓝图 · 每日一题 · 自定义蓝图 |
| **记忆翻牌** | 15 枚色盲安全的木刻自然图腾翻牌配对，带可跳过预览倒计时条与零死锁抢断翻牌，支持单人计时与**本地双人同屏对战**（轮次木牌 + 配对奖励回合 + 胜者仪式） | 4 档规模（`4×3`、`4×4`、`6×4`、`6×5`）· 单人 / 双人 |
| **推箱仓库** | 支持棋盘直点/直线连走、手势滑动与键盘推箱，平滑插值位移、实时**双箱 / 2×2 冻结死锁预警**、最短路径 BFS 提示，并支持加载外部关卡包 | 54 关手工分章（4 章）+ 内置扩展包 + `.xsb`/`.txt`/`.json` 导入 |
| **木刻数独** | 唯一解验证（`0.04ms` MRV 求解器）、自动剪枝且支持撤销的草稿笔记、数字盘剩余计数与填满降噪灰显、实时冲突高亮与 L1–L4 渐进提示 | 18 关唯一解谜题（`4×4` 启蒙、`6×6` 进阶、`9×9` 经典） |

### 工坊收藏册与贴心细节

| 深胡桃夜间模式 | 工坊收藏册（印章地图） | Web / WASM 浏览器试玩 |
|:-:|:-:|:-:|
| ![深胡桃夜间模式](assets/screenshots/home_walnut.png) | ![工坊收藏册](assets/screenshots/collection.png) | ![Web WASM 试玩](assets/screenshots/web_demo.png) |

- **工坊收藏册**：集成了 4 大区域共 56 关的**印章地图**、**4 款工艺桌面材质**（开箱可用 *日光桦木* / *深胡桃*，集齐 6 枚印章解锁 *鼠尾草毛毡*、12 枚解锁 *蜂蜜雪松*），以及 **15 枚木刻自然图腾**展柜。
- **免费 4 级渐进提示**：卡关时可按需逐步开启 **L1**（区域微光）→ **L2**（方向/候选）→ **L3**（精确下一步）→ **L4**（自动求解，0★ 且不覆盖个人最佳）；切换至「大师」档可关闭 L3/L4 进行纯粹自律挑战。
- **更多细节**：中英文一键切换（与音效、档位、桌面材质一起自动持久化到本地）、30 分钟护眼休息提醒，以及木块拼图离开自动存档续玩。

### 常用快捷键

| 操作 | 按键 / 方式 |
|------|-----------|
| 分层返回 / 关闭弹层 | `Esc`（弹窗 → 浮层 → 拖拽/选中状态 → 返回木盒首页） |
| 木块拼图：放置 / 拾取 / 移除 | 从托盘拖拽或左键点击落槽（实体格磁吸）· 右键移除已放木块 |
| 木块拼图：手中 / 空中旋转翻转 | `R`（旋转）· `F`（翻转）· 滚轮或拖拽中右键旋转 |
| 推箱子与数独：移动 / 选格 | `方向键` / `WASD` 或棋盘直点 / 滑动 |
| 撤销 / 重做 | `Ctrl+Z` / `Ctrl+Shift+Z` 或 `Ctrl+Y`（macOS：`Cmd+Z` / `Cmd+Shift+Z` / `Cmd+Y`；推箱亦支持裸按 `Z` 撤销） |
| 防误触可撤销重置 | `Shift+R` 或重置按钮（重置前压入撤销栈，一键可恢复） |
| 帮助面板 | `H` |

---

## 开发者与贡献指南

### 本地验证与测试

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test                                         # 539+ 桌面端单测、跨端差分、升级夹具、Fuzz 与 Monkey
cargo test --release -- perf_under_100ms_release   # 求解性能门禁（< 100ms，实测约 0.02s）
cargo test --manifest-path web/wasm/Cargo.toml     # 12 个纯 Rust WASM 引擎与跨端差分测试
./scripts/perf-guard.sh                            # 12 项性能、搜索节点与产物体积基线守护
python3 scripts/web-e2e.py --browsers chromium     # 无头 Chromium 桌面（1280×800）+ 移动（390×844）E2E
bash -n scripts/*.sh
```

### 打包与部署脚本

- **macOS `.app` & `.dmg`**：`./scripts/package-macos-dmg.sh --dry-run`
- **Linux `.deb` / AppImage**：`cargo deb` 或 `./scripts/build-linux-appimage.sh`
- **Web/WASM 离线包**：`./scripts/build-web-demo.sh`（推送 `main` 由 `.github/workflows/pages.yml` 自动发布至 GitHub Pages）

### 目录结构与深入文档

```text
src/         # Rust 桌面端源码（core 抽象、4 款游戏引擎、meta 进度层、iced UI）
web/         # 独立零依赖 Rust wasm32 引擎与离线浏览器壳层
assets/      # 31 枚定制 SVG、7 份木质 Foley WAV、图标、推箱子扩展包与中英实机截图
benchmarks/  # 跨端差分一致性黄金夹具与 12 项性能基线定义
scripts/     # 跨平台打包、签名、Web/WASM 构建、性能守卫与无头 Web E2E 脚本
packaging/   # macOS Hardened Runtime 权限与 Windows NSIS / WiX v4 MSI 安装配置
docs/        # 主规格、发版签名与 L3 发版验收手册、玩家指南
```

| 想进一步了解… | 查看文档 |
|--------------|---------|
| 玩法交互红线（`P1–P6`）、跨端一致性与 QA 治理规范 | [`AGENTS.md`](AGENTS.md) |
| 桌面端架构、模块边界与 Trait 设计 | [`src/README.md`](src/README.md) |
| Web/WASM 引擎设计与产物体积预算 | [`web/README.md`](web/README.md) |
| 跨平台打包、签名公证与 L3 发版验收手册 | [`docs/RELEASE-SIGNING.md`](docs/RELEASE-SIGNING.md) · [`scripts/README.md`](scripts/README.md) |
| 产品定位与视觉规范单一真相源 | [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md) |
| 详细玩家指南 | [`docs/user-guide.md`](docs/user-guide.md) |

**技术栈**：Rust（`1.87+`）· [iced](https://github.com/iced-rs/iced) 0.13 · [rodio](https://github.com/RustAudio/rodio) 0.19 · 零依赖 `wasm32-unknown-unknown` · [proptest](https://github.com/proptest-rs/proptest)

## 许可证

[MIT](LICENSE)
