# 逻辑木拼 · Logic Wood Puzzle

[English](README.md) | 简体中文

**一款温暖、纯离线、零广告的木质益智游戏合集 —— 把 4 款经典木盒逻辑游戏装进跨平台桌面端与零安装浏览器试玩版。不联网、不弹窗、不锁体力。**

> **[立即在线试玩（浏览器零安装 Web/WASM 版）→](https://pengxianghao21.github.io/logic-wood-puzzle/)** · **[下载桌面完整版 →](https://github.com/pengxianghao21/logic-wood-puzzle/releases)**

![逻辑木拼 — 日光手作工坊首页](assets/screenshots/home.png)

| 木块拼图 | 记忆翻牌 | 推箱仓库 | 木刻数独 |
|:-:|:-:|:-:|:-:|
| ![木块拼图](assets/screenshots/tiling.png) | ![记忆翻牌](assets/screenshots/memory.png) | ![推箱仓库](assets/screenshots/sokoban.png) | ![木刻数独](assets/screenshots/sudoku.png) |

### 为什么选它？

- **4 款完整木质游戏，120+ 手工关卡与挑战**：木块拼图（24 关障碍棋盘 + 26 款剪影蓝图 + 蓝图编辑器 + 每日一题）、记忆翻牌（单人 + 双人同屏）、推箱仓库（54 关 + 外部关卡包）、木刻数独（4×4 / 6×6 / 9×9）。
- **纯离线 · 零氪金 · 亲子友好**：零广告、零金币体力、零断签惩罚；全部游戏内置免费 4 级渐进提示、真实木块 Foley 音效与色盲安全木纹/缺口识别。
- **开箱即玩**：提供 macOS / Windows / Linux 原生安装包，也支持纯 Rust WebAssembly 离线浏览器试玩（gzip 后全包仅约 `165 KiB`，零外部 CDN）。

---

## 快速开始

### 方式一：打开浏览器立即在线试玩（零安装）

直接访问 **[https://pengxianghao21.github.io/logic-wood-puzzle/](https://pengxianghao21.github.io/logic-wood-puzzle/)** —— 纯 Rust WebAssembly 在本地浏览器运行（全包 gzip 后约 `165 KiB`、零追踪、加载后离线可玩）。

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
| **木块拼图** | 拖拽、旋转（`R`）、翻转（`F`）19 块木质积木填满异形障碍底盘；内置 `0.02s` 回溯求解器、本地每日种子，以及支持可解性验证与 JSON 导出/导入的 6×11 **剪影蓝图编辑器** | 24 关阶梯障碍 · 26 款创意蓝图 · 每日一题 · 自定义蓝图 |
| **记忆翻牌** | 15 枚色盲安全的木刻自然图腾翻牌配对，支持单人计时与**本地双人同屏对战**（轮次木牌 + 配对奖励回合 + 胜者仪式） | 4 档规模（`4×3`、`4×4`、`6×4`、`6×5`）· 单人 / 双人 |
| **推箱仓库** | 键盘或点击相邻格推箱，实时**双箱 / 2×2 冻结死锁预警**、最短路径 BFS 提示，并支持加载外部关卡包 | 54 关手工分章（4 章）+ 内置扩展包 + `.xsb`/`.txt`/`.json` 导入 |
| **木刻数独** | 唯一解验证（`0.28ms` MRV 求解器）、自动剪枝草稿笔记、实时冲突高亮，支持键盘与底部实体木质数字键 | 18 关唯一解谜题（`4×4` 启蒙、`6×6` 进阶、`9×9` 经典） |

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
| 返回合集首页 | `Esc`（任意界面） |
| 木块拼图：放置 / 拾取 / 移除 | 从托盘拖拽 · 左键点击 · 右键点击 |
| 木块拼图：旋转 / 翻转 | `R` / `F`（或点击屏内按钮） |
| 推箱子与数独：移动 / 选格 | `方向键` / `WASD` 或鼠标点击 |
| 撤销 / 重做 | `Ctrl+Z` / `Ctrl+Shift+Z`（macOS：`Cmd+Z` / `Cmd+Shift+Z`） |
| 帮助面板 | `H` |

---

## 开发者与贡献指南

### 本地验证与测试

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test                                         # 507 个桌面端单元与集成测试
cargo test --release -- perf_under_100ms_release   # 求解性能门禁（< 100ms，实测约 0.02s）
cargo test --manifest-path web/wasm/Cargo.toml     # 11 个纯 Rust WASM 引擎测试
bash -n scripts/*.sh
```

### 打包与部署脚本

- **macOS `.app` & `.dmg`**：`./scripts/package-macos-dmg.sh --dry-run`
- **Linux `.deb` / AppImage**：`cargo deb` 或 `./scripts/build-linux-appimage.sh`
- **Web/WASM 离线包**：`./scripts/build-web-demo.sh`（阿里云轻量服务器一键部署：`./scripts/deploy-web-aliyun.sh`）

### 目录结构与深入文档

```text
src/         # Rust 桌面端源码（core 抽象、4 款游戏引擎、meta 进度层、iced UI）
web/         # 独立零依赖 Rust wasm32 引擎与离线浏览器壳层
assets/      # 31 枚定制 SVG、7 份木质 Foley WAV、图标、推箱子扩展包与实机截图
scripts/     # 跨平台打包、签名、Web/WASM 构建与静态部署脚本
packaging/   # macOS Hardened Runtime 权限与 Windows NSIS / WiX v4 MSI 安装配置
docs/        # 主规格、发版签名手册与玩家指南
```

| 想进一步了解… | 查看文档 |
|--------------|---------|
| 桌面端架构、模块边界与 Trait 设计 | [`src/README.md`](src/README.md) |
| Web/WASM 引擎设计与产物体积预算 | [`web/README.md`](web/README.md) |
| 跨平台打包、签名公证与静态站点部署手册 | [`docs/RELEASE-SIGNING.md`](docs/RELEASE-SIGNING.md) · [`scripts/README.md`](scripts/README.md) |
| 产品定位与视觉规范单一真相源 | [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md) |
| 详细玩家指南 | [`docs/user-guide.md`](docs/user-guide.md) |

**技术栈**：Rust（`1.87+`）· [iced](https://github.com/iced-rs/iced) 0.13 · [rodio](https://github.com/RustAudio/rodio) 0.19 · 零依赖 `wasm32-unknown-unknown` · [proptest](https://github.com/proptest-rs/proptest)

## 许可证

[MIT](LICENSE)
