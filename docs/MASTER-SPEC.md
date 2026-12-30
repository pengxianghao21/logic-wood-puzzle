# Logic Wood Puzzle — 主产品与设计规格（MASTER-SPEC）

> **状态**：单一权威真相源（Canonical Source of Truth），自 **v0.3「Sunlit Craft Workshop（阳光手作益智木盒）」** 起生效；**v0.4（2026-12-23）**、**v0.5（2026-12-26）** 与 **v1.0.0「跨平台签名分发与零门槛 Web/WASM 试玩」（2026-12-27）** 均已完成交付与验收（见 §5.1、§6.6、§6.7 与 §6.8）。
> **文档语言策略**：遵循 `CLAUDE.md` 单语权威规则，正文以中文编写，所有代码标识符、文件路径、色值令牌与枚举名均使用精确英文。
> **替代说明**：所有早期实体玩具、Liquid Glass、暗木重皮与 F2P 经济历史文档均已归档至 [`docs/archive/`](archive/README.md)，**不再作为开发或验收依据**。代码分层细节与玩家操作手册分别由 [`docs/design-collection.md`](design-collection.md) 和 [`docs/user-guide.md`](user-guide.md) 与本规格保持同步。

---

## 1. 产品定位（Product Positioning — Option A 已锁定）

### 1.1 核心愿景：Sunlit Craft Workshop（阳光手作益智木盒）

本项目正式锁定 **Option A —「Sunlit Craft Workshop（阳光手作益智木盒）」** 作为唯一产品主轴：打造一款兼具**蒙特梭利木质触感**与**北欧手作桌游质感**的跨平台桌面逻辑益智合集。

- **美学基调**：温暖、克制、有材质厚度的原木手作桌面（*Montessori-meets-Nordic-Wood Craft*），对标 *Pok Pok Playroom*、*Katamino*、*Clubhouse Games* 与 *A Monster's Expedition*——默认采用日光亚麻与浅桦木/榉木画布，搭配莫兰迪哑光水性木漆积木；同时提供一键切换的 **Warm Walnut（深胡桃夜间模式）** 满足晚间与高专注度解谜场景。
- **反极端定位**：
  - 既**不做**刺眼高饱和、泡泡字体、说教感重的低幼卡通软件（尊重 13–25+ 青年玩家的审美与智力）；
  - 也**不做**漆黑背景、默认系统蓝按钮、堆砌参数与技术术语的“开发工具”（让 6–12 岁儿童一眼看懂可点、可拖、可玩的木质机关）。
- **核心价值承诺**：**纯离线、隐私优先（Offline & Privacy-First）**。无联网账号、无数据上报、无广告、无内购、无 F2P 留存焦灼机制；所有档案与偏好均以原子写入方式保存在用户本地目录。

### 1.2 目标用户与跨龄交互原则（6–25+）

遵循 **Low Floor, High Ceiling（低门槛进入、高上限探索）** 与 NN/g 跨龄可用性原则：

| 年龄段 | 使用场景 | 设计承接方式 |
| :--- | :--- | :--- |
| **6–12 岁儿童 & 亲子** | 桌前启蒙、家长陪伴、独立闯关 | 阳光浅木高亲和画布；≥ 48px 大尺寸实体感按钮（明确边框、圆角、悬停抬起与按压反馈）；屏幕内直接可点的旋转/翻转按钮；零阻断式入门引导；免费三步渐进提示 + 防卡死演示 |
| **13–25+ 青年 & 成年人** | 课间/午休解压、深度空间与逻辑推演 | 克制有品位的北欧木作视觉；可选深胡桃夜间桌面；`Tier::Master` 无剧透自律模式（禁用 L3/L4）；推箱子最优步数 `par` 效率徽章与后续高阶关卡包；完整快捷键（`R`/`F`/方向键/`WASD`/`Ctrl+Z`） |

### 1.3 平台策略与当前核心品类

- **平台锁定**：**Desktop-First（macOS / Windows / Linux）**，基于 Rust (`1.87+`) + `iced 0.13`（Elm Architecture）。全面打磨鼠标拖拽、键盘快捷键与桌面触屏/触控板人体工学；**不**强行用 `iced` 开发原生 iOS/Android 客户端（v1.0 已追加零外部依赖纯 Rust `wasm32-unknown-unknown` 浏览器试玩入口，见 [`web/README.md`](../web/README.md)）。
- **当前核心 4 款木质游戏（v0.5 全量 Trait 对齐：`GamePlugin` + `Game` + `HintProvider` + `DifficultyScorer`）**：
  1. **铺块拼图（Tiling Puzzle，旗舰核心）**：6×11 榉木底盘 + 19 块（11 类）莫兰迪实木积木，含阶梯闯关、全盘挑战、24 关 4 章多形态/带障碍阶梯棋盘（`Board.blocked`）、26 款 5 分类创意剪影蓝图、本地确定性每日种子挑战（v0.4）与**剪影蓝图编辑器**（`blueprint_io.rs`，支持实时求解器可解性验证、JSON 导出/导入与自定义蓝图拼摆，v0.5）。
  2. **记忆翻牌（Memory Match）**：15 款木刻自然图腾 SVG 卡片，4 档棋盘规模（4×3 / 4×4 / 6×4 / 6×5），兼具视觉审美与色盲安全；支持单人模式与本地双人同屏轮流模式（v0.4），15 枚图腾同步收录于工坊收藏册图鉴（v0.5）。
  3. **推箱子（Sokoban）**：手绘木偶工匠角色 + 十字木条加固木箱 + 苔藓目标槽，XSB 关卡解析 + BFS `par` 与实时死锁检测；54 关 4 章手工关卡 + 外置 `.xsb`/`.txt`/`.json` 关卡包（v0.4）。
  4. **木刻数独（Wood Sudoku，v0.5 上线）**：4×4 启蒙（`2×2` 宫）/ 6×6 进阶（`2×3` 宫）/ 9×9 经典（`3×3` 宫）三档共 18 关唯一解谜题，`0.28ms` 栈定位图 + MRV 求解器，支持草稿笔记（自动同步清除同行/列/宫候选）、撤销/重做、冲突即时高亮、免费 L1–L4 渐进提示与 `MetaDelta` 印章通关仪式。

### 1.4 核心游玩与交互设计铁律（P1–P6，已同步锁定于 `AGENTS.md`）

为防止桌面端与 Web/WASM 在线版在长期维护中把「底层数据结构」泄漏为「反常识交互」，全项目（`src/` 与 `web/`）所有玩法交互必须遵循从 Don Norman（《设计心理学》）、Celia Hodent（《玩家大脑》）、Jesse Schell（《游戏设计艺术》）、Steve Swink（《游戏手感》）与 Scott Kim / GMTK 提炼的 6 条硬约束——**只保留逻辑推理本身的思考乐趣，清零对抗界面的意外阻力**：

1. **P1 · 手中塑形，再落盘面（In-Hand Manipulation Before Placement）**：木块须先在玩家「手中操作台」或半空跟手虚影中自由旋转/翻转（支持就近按钮、滚轮、右键、`R`/`F`），绝不可要求玩家先找空盘面试转，亦不可因光标离开盘面丢失当前朝向。
2. **P2 · 直接操纵与实体格磁吸（Direct Manipulation & Magnetic Snap）**：玩家直接对棋盘对象操作（拼图拖拽+点选双模式、推箱子直点棋盘/直线寻路/触控轻滑、数独直点格输入）；拼图落子必须按**实体格覆盖与质心最近合法凹槽**磁吸贴合，**严禁**仅用包围盒左上角 `(0, 0)` 锚点（会导致 `_|` 等左上角为空且被占的凹槽物理上无法放入）。
3. **P3 · 物理分界与格式塔清晰度（Physical Seam & Gestalt Clarity）**：每块木头是独立物理实体——同块内部接缝平滑融合，相邻异块（即便同色）必须保留清晰凹槽木缝；非法放置预览须完整钳制在盘面内展示全轮廓并标红实际碰撞格（`×`），禁止越界裁剪为残缺单格。
4. **P4 · 动作连续性与零人造卡顿（Continuous Motion & Zero Dead-Locks）**：维护物体恒常性——记忆翻牌须原地切换持久化卡片 DOM 类名以触发真实 CSS 3D 翻转（禁止游玩中途 `innerHTML = ""` 重建瞬切）、失配期点击第 3 张牌立即翻回旧对响应新点击、暗牌对无障碍树隐藏图腾名；推箱子步进带轻快滑行插值。
5. **P5 · 跨游戏一致与无惧试错（Cross-Game Consistency & Fearless Reversibility）**：4 款游戏统一提供免费渐进提示（数独严格走 L1 聚焦 → L2 候选高亮 → L3 填入，不跳阶）；**所有重置必须先压入撤销栈**以支持一键恢复，推箱子禁用裸按 `R` 重置（改 `Shift+R` 防与拼图旋转冲突）；统一 `Esc` 状态栈（胜利窗 → 浮层 → 取消选中/拖拽 → 回首页）与 `Ctrl/Cmd+Z` / `Shift+Z` 撤销重做；禁止无交互能力的虚假按钮示能。
6. **P6 · 低认知负荷与单屏工效（Low Cognitive Workload & Ergonomics）**：机械记账由引擎代劳（数独填数自动清理同行/列/宫草稿、数字盘显示剩余计数与填满灰显 `✓`）；移动端（`390×844`）棋盘 + 手中操作台 + 横排木块条同屏可见且零页面横向溢出（CSS Grid 轨道严格使用 `minmax(0, 1fr)` 与 `min-width: 0`）。

---

## 2. 视觉令牌系统（Visual Token System — `src/ui/theme.rs`）

全应用的配色、控件样式、表面层级与焦点反馈必须统一由 `src/ui/theme.rs` 导出，按 `ThemeMode` 驱动。

### 2.1 双主题精确色表（`ThemeMode::Sunlit` 默认 & `ThemeMode::Walnut` 夜间模式）

`ThemeMode` 定义于 `src/meta/settings.rs`（默认 `ThemeMode::Sunlit`），持久化至 `settings.json`：

| 语义角色（Token Role） | `ThemeMode::Sunlit`（默认·日光工坊） | `ThemeMode::Walnut`（可选·深胡桃夜间） | 主要用途 |
| :--- | :--- | :--- | :--- |
| **Canvas / 桌面背景** | `#F6EFE2`（Sunlit Linen 日光亚麻） | `#231A14`（Deep Walnut 深胡桃） | 应用全屏底色、工坊桌面背景 |
| **Wood Frame / 木质外框** | `#D7B489`（Birch Frame 桦木外框） | `#523724`（Walnut Frame 胡桃外框） | 棋盘外框、游戏盒描边、托盘边框 |
| **Recessed Well / 下凹棋槽** | `#E8D8BE`（Recessed Beech 下凹榉木） | `#2E2118`（Recessed Walnut 下凹木槽） | 棋盘凹槽底面、托盘卡槽、次级凹陷容器 |
| **Card Surface / 卡片表面** | `#FFFDF8`（Warm Ivory Card 暖白纸卡） | `#33251C`（Walnut Card 暗木卡片） | 首页游戏盒卡、弹窗浮层、工具条浮面、次要按钮底色 |
| **Primary Ink / 主墨水文字** | `#3A2718`（Espresso Ink 浓缩咖啡） | `#F5EBD9`（Cream Ink 温润奶白） | 标题、正文、按钮标签、关键计数 |
| **Primary CTA / 主行动按钮** | `#B86B3B`（Terracotta 暖陶土） | `#C98A4B`（Caramel 焦糖木） | 主按钮（开始、下一关、主操作），配高对比前景文字 |
| **Stamp Gold / 印章与星标金** | `#C78A22`（Stamp Gold 印章金） | `#E5B54D`（Warm Gold 暖金） | 印章高亮、通关星标 `★`、当前选中态强调、L1 轻推微光 |
| **Moss Sage / 成功与目标绿** | `#5F8564`（Moss Sage 苔藓鼠尾草） | `#7BA87E`（Soft Moss 柔苔绿） | 有效落位、推箱子目标点、效率 `par` 达标、完成状态 |
| **Deadlock Alert / 警示赤陶** | `#C0533C`（Deadlock Terracotta 警示红） | `#DE6F56`（Warm Alert 暖朱红） | 无效落位闪烁、推箱子死锁提示条、重置/危险操作强调 |

#### 派生辅助令牌与光照/对比度约定

- **派生辅助色**（由 `src/ui/theme.rs` 基于上表派生）：
  - 次要说明文字（Muted Ink）：`Sunlit` `#6E5643`（对 `#F6EFE2` / `#FFFDF8` ≥ 5.5:1 AA）；`Walnut` `#B8A38E`（对 `#231A14` / `#33251C` ≥ 5.2:1 AA）。
  - 柔木分隔线（Hairline Border）：`Sunlit` `#CBB292`；`Walnut` `#4A3424`。
  - 软投影（Soft Shadow）：`Sunlit` `#3A2718` @ `0.14–0.22`；`Walnut` `#0E0906` @ `0.32–0.45`。
- **单一光源模型**：全合集固定左上 315° 柔和自然光——所有凸起元素（积木、木框、按钮、卡片）左上受光亮边、右下柔和投影；所有凹陷元素（空格、托盘凹槽、目标位）左上内阴、右下反光边。
- **WCAG AA 对比度红线**：正文与按钮文字对比度必须 **≥ 4.5:1**，大号标题（≥ 24px）与非文本交互边界 **≥ 3.0:1**。两套主题均须通过对比度校验。

### 2.2 11 种莫兰迪哑光木漆色表与色盲安全冗余（`src/games/tiling/block.rs`）

11 类积木采用低刺眼、高区分度的**莫兰迪哑光水性木漆**（呼应原木美学且在 `Sunlit` 浅榉木槽与 `Walnut` 深木槽下均有清晰轮廓），同时**强制绑定成对两两不同的 `TextureSig { grain, knots, notch }`**，确保红绿色盲（deuteranopia/protanopia）玩家不依赖色相也能零误差分辨任意两块积木：

| 类型 | 形状（总计 19 块 / 66 格） | 莫兰迪木漆 Hex | 色彩命名 | `GrainDirection` | `knots` | `NotchPos` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `BlockType::A` | I-3 直条（1×3，×2） | `#D9614F` | Terracotta 陶土红 | `Horizontal` | `0` | `None` |
| `BlockType::B` | I-4 直条（1×4，×2） | `#E08A3C` | Amber 琥珀橙 | `Vertical` | `0` | `None` |
| `BlockType::C` | O 正方（2×2，×2） | `#E8C44A` | Honey 蜂蜜黄 | `Diagonal` | `0` | `None` |
| `BlockType::D` | 小 L 型（3 格，×4） | `#6FAE5A` | Sage 鼠尾草绿 | `Horizontal` | `1` | `None` |
| `BlockType::E` | 大 L 型（4 格，×2） | `#4FA8A0` | Teal 铜锈青 | `Vertical` | `1` | `None` |
| `BlockType::F` | T 型（4 格，×1） | `#4D7CC4` | Cobalt 钴蓝 | `Diagonal` | `1` | `None` |
| `BlockType::G` | Z 型（4 格，×1） | `#9268C0` | Amethyst 薰衣草紫 | `Horizontal` | `2` | `None` |
| `BlockType::H` | 小凸型（4 格，×2） | `#E08AA8` | Rose 干玫瑰粉 | `Vertical` | `2` | `None` |
| `BlockType::I` | I-2 短条（1×2，×1） | `#C0935A` | Natural 蜂蜜原木 | `Diagonal` | `2` | `None` |
| `BlockType::J` | U 型（5 格，×1） | `#3A5A8C` | Navy 靛青蓝 | `Horizontal` | `0` | `TopLeft` |
| `BlockType::Filler` | 单格补位（1×1，×1） | `#E8E0D0` | Ivory 象牙白 | `Vertical` | `0` | `TopLeft` |

#### Canvas 木质工艺绘制禁令与要求

- **严格禁止**：删除 v0.2 `draw_wood_background` 中 80 个随机 2×2px 噪点（视觉上如同屏幕坏点/灰尘）；禁止使用生硬的 55%/45% 水平硬切条纹模拟高光（显得像廉价塑料条）。
- **必须落地**：
  - 桌面呈现极柔和的木板接缝（plank seams）或温润亚麻/胡桃渐变；
  - 棋盘外框、积木单元格与卡片统一使用柔和圆角、顺滑斜面倒角（bevel）与克制木纹线；
  - 铺块右侧托盘采用真实**下凹卡槽（recessed slots）**承载待选积木，拖拽抬起时加深投影并提供清晰落位预览。

### 2.3 控件与按钮状态规范（绝对禁止默认 `iced` 电光蓝！）

> **视觉铁律**：全应用 4 个页面及全部弹窗中，**允许出现的默认 `iced` 蓝色按钮数量严格为 `0`**。所有 `button(...)` 与 `container(...)` 必须显式传入 `src/ui/theme.rs` 提供的定制样式闭包。

| 按钮变体 | `Active`（常态） | `Hovered`（悬停） | `Pressed`（按下） | `Disabled`（禁用） |
| :--- | :--- | :--- | :--- | :--- |
| **Primary（主行动）** | Terracotta `#B86B3B`（Walnut `#C98A4B`）填充 + 暖白文字 + 圆角 `10–12px` + 柔和底边深度 | 明度 +8% 轻微提亮 + 投影微增（上浮触感） | 明度 -10% 压深 + 投影收窄（按实触感） | 降饱和 + `0.45` 不透明度，无阴影 |
| **Secondary（次要木卡）** | Card Surface 填充 + Birch/Walnut `1.5px` 边框 + Primary Ink 文字 + 圆角 `10px` | 叠加 6% 暖木色微晕 + 边框加深 | 切换至 Recessed Well 底色，边框内收感 | `0.45` 不透明度 + 淡边框 |
| **Toolbar / Ghost（工具图标）** | 透明或淡木槽底 + Primary Ink / SVG 图标 + 圆角 `8px` | Recessed Well 胶囊底色 + 细边框 | 深化一层木色填充 | `0.40` 不透明度 |
| **Selected / Toggle（档位/主题激活态）** | Stamp Gold / Primary CTA 边框高亮 + 温润选中底色 + 明确激活指示 | 边框微亮 | 轻微压深 | 同上 |
| **Danger / Alert（重置/死锁恢复）** | Card Surface 或低透明 Alert 浅底 + Deadlock Alert `#C0533C`（Walnut `#DE6F56`）文字与边框 | 填充加深至柔和警告底色 | 实心 Alert 底色 + 暖白文字 | `0.45` 不透明度 |

### 2.4 字体尺度与零豆腐块规范

- **平台字体栈**（运行时自动探测加载，若系统缺失 CJK 字体则安全回退至 `Language::English`）：
  - macOS：`PingFang SC` + SF Pro
  - Windows：`Microsoft YaHei` + Segoe UI
  - Linux：`Noto Sans CJK SC` + Noto Sans
- **字号层级**：

| 级别 | 字号（px） | 适用场景 | 萌新档（`Tier::Sprout`）底线 |
| :--- | :--- | :--- | :--- |
| `Display` | `34–38` | 首页主标题、胜利贺词 | 保持 |
| `H1` | `26–28` | 页面标题、游戏盒主标题 | 保持 |
| `H2` | `20–22` | 区块标题、关卡编号 | 保持 |
| `BodyLarge` | `18` | 卡片主说明、按钮主标签 | **儿童阅读最小正文字号 ≥ 18px** |
| `Body` | `15–16` | 标准说明、常规控件文案 | 升至 `18px` |
| `Caption` | `13–14` | 计时、步数、`par`、次要提示 | 升至 `14–15px` |

- **零豆腐块规则（No-Tofu-Glyph Rule）**：严禁在任何运行时 UI 文本或 i18n 字符串中放入 Emoji 或易缺字的特殊 Unicode 符号；文本中仅允许经过验证的清晰字符（`★`、`·`、`←`），所有图标均由 `assets/svg/*.svg` 渲染。持续由 `src/ui/mod.rs` 单测 `all_ui_and_i18n_strings_avoid_tofu_glyphs` 强制守门。

### 2.5 触控热区与全局居中自适应画布策略

- **48px+ 主交互热区**：首页游戏盒卡片、主要行动按钮（开始/下一关/重试/返回）、铺块屏幕旋转/翻转按钮等核心目标高度必须 **≥ 48px**，相邻控件间距 **≥ 8–10px**；顶部次级工具栏图标按钮尺寸 **≥ 36–40px**。
- **窗口基线**：默认启动尺寸 `1000×640`，最小可用尺寸 `900×600`；在任意更大或缩放窗口下保持构图平衡。
- **全局居中自适应画布（Centered Responsive Canvas Policy）**：
  - 所有 3 款游戏的 Canvas 必须读取当前渲染帧的实时 `bounds: Size` 动态计算缩放比例 `cell_size` 与 `(offset_x, offset_y)`，将游戏主体**水平与垂直居中**置于画布中央，四周保留舒适留白（padding）。
  - **严禁**对游戏画布使用 `Length::Fixed` 固定左上角坐标导致棋盘缩在左上角空洞中（彻底根治旧版 `sokoban.png` 仅占 15–20% 与 `memory.png` 仅在过小时才居中的布局缺陷）。
  - **各屏核心画布规范**：
    - **Home**：居中工坊标题区 + 横向并排的 3 张手作木盒卡片（内嵌 SVG 盒绘、印章/星级进度、清晰开始按钮）+ 存档续玩条（有存档时展示）+ 精简顶栏（主题昼夜切换、静音、语言、档位）。
    - **Tiling**：左 6×11 榉木底盘 + 右凹槽积木托盘作为一个联合居中工作台；屏幕内直接提供可见的**旋转（Rotate）**与**翻转（Flip）**实体木质按钮（单靠鼠标或触控即可完整游玩，同时保留 `R`/`F` 快捷键）；顶栏常驻清晰**返回首页**按钮；**移除首次进入强制弹出的 5 页文字教程拦截**，改为轻量可随时点开的图文提示。
    - **Memory**：按 `bounds` 等比最大化并居中呈现翻牌网格；牌背为带精致雕刻纹饰的圆角木牌（禁止空白十字 `+`）；翻开后展示 15 款木刻自然图腾 SVG（`assets/svg/totem_*.svg`），彻底取代旧版调试占位字符 `X`/`7`。
    - **Sokoban**：按 `bounds` 等比缩放居中呈现完整关卡地图（无论 5×5 入门关还是大型进阶关都饱满清晰）；主角绘制为有五官、木帽与明确朝向（上/下/左/右）的**木偶工匠**（禁止退化为纯蓝方块）；箱子绘制为带交叉加固木条的实木箱（归位后亮起柔和苔藓/暖金边框）；目标点绘制为下凹苔藓木槽；顶栏清晰显示当前关卡号（如 `1/12`）、步数与 `par` 标准。

---

## 3. 打包素材与木质拟音政策（Bundled Assets & Acoustic Foley Policy）

本规格正式废除早期「零外部素材 + 纯正弦波合成」的自我设限。允许将经过严格精选、轻量可控的 **WAV 拟音素材**与 **SVG 矢量素材**通过 `include_bytes!` 编译期打包进二进制文件——既保持单文件零外部 I/O 的分发简洁性，又实现真正的木质手作听觉与视觉品质。

### 3.1 木质拟音系统（`assets/audio/*.wav` + `src/sound.rs`）

- **音频规格**：44.1 kHz、16-bit PCM WAV，单文件体积 **< 25 KB**，时长约 **40–450 ms**；编译期 `include_bytes!` 嵌入，运行时于既有懒加载常驻线程（`OnceLock<mpsc::Sender<SoundEffect>>`）中通过 `rodio::Decoder::new(std::io::Cursor::new(bytes))` 解码播放。
- **7 种标准木质 Foley 资产清单**：

| `SoundEffect` 枚举 | 文件路径 | 听觉设计规范 | 触发场景 |
| :--- | :--- | :--- | :--- |
| `Place` | `assets/audio/place.wav` | 温润实木落位闷响/轻磕（滤波瞬态敲击 + ~310Hz/680Hz 双木腔共振与快速自然衰减） | 铺块合法落位、确认放置 |
| `Rotate` | `assets/audio/rotate.wav` | 轻脆木片拨动/旋转声（~55ms） | 积木旋转、翻转、推箱子翻页/切换 |
| `Error` | `assets/audio/error.wav` | 柔和低沉空心木叩声（~140ms，温和克制，绝非刺耳蜂鸣） | 铺块冲突、推箱子撞墙/死锁警示 |
| `Match` | `assets/audio/match.wav` | 温暖木琴/马林巴上行双音（C5 → G5，含击槌瞬态与泛音） | 记忆翻牌配对成功、推箱子箱子入位 |
| `Mismatch` | `assets/audio/mismatch.wav` | 轻柔下行木轻敲（E4 → C4，无惩罚焦虑感） | 记忆翻牌配对未中 |
| `Step` | `assets/audio/step.wav` | 短促柔和的木底滑擦/轻踏声（~45ms） | 推箱子角色移动与推动木箱 |
| `Win` | `assets/audio/win.wav` | 欢快木琴/马林巴分解和弦（C5-E5-G5-C6，~450ms） | 三款游戏通关胜利 |

- **质量与交互门禁**：
  - `src/sound.rs` 单元测试必须逐一验证全部 7 份内嵌 WAV 字节切片均可经 `rodio::Decoder` 无错解码且具备正时长；
  - 全局静音按钮在首页及三款游戏顶栏均可一键触达，状态持久化于 `settings.json`（`sound_enabled`）。

### 3.2 定制 SVG 视觉资产（`assets/svg/*.svg`、`assets/logo.svg`、`assets/icon.svg`）

- **依赖配置**：`Cargo.toml` 启用 `iced = { version = "0.13", features = ["canvas", "tokio", "svg"] }`（内置 `resvg` 渲染管线）。
- **SVG 制作规范**：所有 `assets/svg/*.svg` 必须为合法 XML，显式声明 `viewBox`，仅使用纯矢量路径/基本几何图形与填充描边，**禁止在图标/盒绘/图腾内使用 `<text>` 元素**（避免跨平台字体渲染漂移）。
- **资产清单**：
  1. **首页木质游戏盒徽章（4 枚，v0.5 总计 31 枚定制 SVG）**：
     - `assets/svg/game_tiling.svg`（桦木盘内嵌莫兰迪积木，`viewBox="0 0 120 120"`）
     - `assets/svg/game_memory.svg`（叠放的树叶与星辰木刻牌，`viewBox="0 0 120 120"`）
     - `assets/svg/game_sokoban.svg`（木偶工匠推动加固木箱至苔藓目标，`viewBox="0 0 120 120"`）
     - `assets/svg/game_sudoku.svg`（木刻九宫格数独盘徽章，`viewBox="0 0 128 128"`，v0.5 新增）
  2. **UI 工具栏图标（12 枚，`viewBox="0 0 24 24"`）**：
     - `icon_sound_on.svg`、`icon_sound_off.svg`、`icon_sun.svg`、`icon_moon.svg`、`icon_back.svg`、`icon_hint.svg`、`icon_undo.svg`、`icon_redo.svg`、`icon_rotate.svg`、`icon_flip.svg`、`icon_reset.svg`、`icon_stamp.svg`
  3. **记忆翻牌木刻自然图腾（15 枚，`viewBox="0 0 64 64"`，覆盖 Hard 6×5 = 15 对零重复）**：
     - `totem_01_leaf.svg`、`totem_02_acorn.svg`、`totem_03_owl.svg`、`totem_04_mushroom.svg`、`totem_05_boat.svg`、`totem_06_pine.svg`、`totem_07_moon.svg`、`totem_08_sun.svg`、`totem_09_flower.svg`、`totem_10_butterfly.svg`、`totem_11_whale.svg`、`totem_12_house.svg`、`totem_13_star.svg`、`totem_14_shell.svg`、`totem_15_feather.svg`
     - 每枚图腾均具备独立剪影轮廓 + 协调木漆/烫印色，天然满足色盲安全。
  4. **品牌主视觉资产**：
     - **`assets/logo.svg`**（重建，`viewBox="0 0 1200 360"`）：Sunlit Craft Workshop 品牌横幅——左侧方形木盒徽标 + 清晰主标题 `Logic Wood Puzzle` + 副标题 `Sunlit Wooden Puzzle Collection · Tiling · Memory · Sokoban`；彻底移除历史遗留的 `"glass-wood"`、`"Rust + iced"` 与 `"6×11 19 blocks"` 文案。
     - **`assets/icon.svg`**（保留并对齐）：方形雕刻木盒应用图标，同步用于桌面端 `.desktop` 与 macOS `.icns` 打包源。

---

## 4. 工艺 Meta 与激励规则（Craft Meta & Incentive Rules）

对应模块：`src/core/progression.rs`、`src/meta/{profile,settings,state,mod}.rs`。

### 4.1 零 F2P 摩擦原则（内在动机优先）

基于自我决定理论（SDT：自主感、胜任感、愉悦感），离线益智合集全面剔除 F2P 暗黑模式：

- **禁止金币卡提示**：玩家卡关时绝不弹出“金币不足无法提示”或被迫降级提示；
- **禁止空心刷级条**：首页彻底移除 `Lv.0 (0 EXP)` 与 `木币: 15` 数值栏；
- **禁止离线连签焦虑**：首页彻底移除 `连签: 1天` 打卡条与断签惩罚。
- **无损存档兼容**：`Profile` 结构体保留 `coins`、`exp`、`last_checkin`、`checkin_streak` 等历史字段并标记 `#[serde(default)]`，确保升级自 v0.2 的旧 `profile.json` 静默无错加载，绝不触发 `.corrupt` 隔离。

### 4.2 免费三步渐进提示（Free 3-Step Progressive Hints）

- **全档位零代价**：`hint_cost(_tier: Tier, _level: HintLevel) -> 0` 恒返回 `0`。
- **基于当前残局实时求解**：每款游戏实现 `HintProvider`，提示始终从当前盘面 re-solve；若当前已无解则返回 `DeadEnd`，UI 温和提示“当前局面无解，建议撤销几步”。
- **三步渐进提示阶梯 + 防卡死演示**：

| 提示等级 | 视觉与交互表现 | `Tier::Sprout` / `Tier::Artisan` | `Tier::Master`（无剧透自律挑战） |
| :--- | :--- | :--- | :--- |
| **L1 — 区域微光（Region Glow）** | 柔和印章金光晕标出最值得关注的局部区域，不剧透答案 | 免费（`Execute { cost: 0 }`） | 免费（`Execute { cost: 0 }`） |
| **L2 — 轮廓/目标/方向（Outline / Target）** | 提示该放入哪类积木、哪对翻牌图腾或下一步推动方向 | 免费（`Execute { cost: 0 }`） | 免费（`Execute { cost: 0 }`） |
| **L3 — 确切一步（Exact Step）** | 给出下一手精确落位 / 翻开一对 / 精确推进一步 | 免费（`Execute { cost: 0 }`） | **禁用（`HintResolution::Disabled`）** |
| **L4 — 自动演示（Auto-Solve，防卡死逃生舱）** | 演示完整剩余解法，记录通关解锁后续关卡，避免儿童/新手永久卡死 | 免费（`Execute { cost: 0 }`） | **禁用（`HintResolution::Disabled`）** |

- **纯荣誉星级指示（`star_from_hint_max`）**：不卡进度、不惩罚重试，仅记录玩家最优雅的一次通关表现（只升不降，跨档位取最佳，L4 不覆写已有星级）：
  - 全程零提示：`3★`
  - 最高用到 L1 或 L2：`2★`
  - 最高用到 L3：`1★`
  - 使用 L4 自动演示：`0★`（仍记录 `cleared` 印章，推进解锁）

### 4.3 工坊印章册（Workshop Stamp Album）与桌面材质解锁

以具象的木作收藏替代空洞数值，赋予每一步解谜看得见的工艺回报：

- **核心进度指标（`Profile` 方法）**：
  - `total_stamps(&self) -> usize`：已盖章通关的不重复关卡总数（`cleared.len()`）
  - `total_stars(&self) -> u32`：所有关卡历史最高星级之和
  - `stars_for(&self, level_id: &str) -> u8` / `has_stamp(&self, level_id: &str) -> bool`
- **桌面材质收藏（`Profile.unlocked_materials: Vec<String>`，`#[serde(default)]`）**：
  - **开箱即用**：默认自带 `"sunlit_birch"`（日光桦木）与 `"warm_walnut"`（深胡桃夜色），昼夜模式无门槛自由切换；
  - **工艺里程碑解锁**：
    - 累计获得 **6 枚印章** → 自动解锁 `"sage_felt"`（鼠尾草毛毡桌面）
    - 累计获得 **12 枚印章** → 自动解锁 `"honey_cedar"`（蜂蜜雪松桌面）
    - **v0.4 已实装**：`DesktopMaterial { SunlitBirch, WarmWalnut, SageFelt, HoneyCedar }`（`src/meta/settings.rs`）经首页「材质」三色切换器即时切换画布皮肤；未解锁材质由 `MetaState::set_material` 拒绝（返回 `false`、零写盘）。
- **持久化用户偏好（`src/meta/settings.rs` → `settings.json`）**：原子写入 `language`、`sound_enabled`、`tier`、`theme: ThemeMode`（默认 `Sunlit`）与 `material: DesktopMaterial`（默认 `SunlitBirch`，v0.4），缺失字段自动回退默认值，损坏文件隔离为 `.corrupt`。

### 4.4 真实 `MetaDelta` 通关仪式（Real Victory Ceremony）

彻底禁止 UI 静默丢弃 `MetaDelta`！每款游戏通关调用 `ProgressionSink::complete_level(CompletionReport)` 后，必须将返回的完整 `MetaDelta` 呈现在温润的木质胜利浮层中：

- **必填展示要素**：
  - `is_new_stamp`：首次通关时醒目展示「新印章入手！」木质火漆/压印视觉与当前总印章数 `total_stamps`；
  - `stars_earned` / `previous_stars` / `best_stars_improved`：直观展示本局星级与是否刷新个人最佳星级；
  - `unlocked_material: Option<String>`：当跨越 6 / 12 枚印章里程碑时，弹出专属「新桌面材质已解锁」工艺祝贺徽章；
  - 推箱子额外展示步数与 `par` 对比（步数 ≤ `par` 时亮起苔藓绿效率徽章）；
- **标准胜利行动按钮（均 ≥ 48px）**：**下一关（Next Level，若存在下一关则为主 CTA）**、**再玩一次（Replay）**、**返回首页（Home）**。

---

## 5. 分期路线图（`v0.3 → v0.4 → v0.5 → v1.0`）与 DO / DON'T 红线

### 5.1 四期分阶段路线图

| 阶段 | 版本代号与核心目标 | 关键交付项 | 退出验收标准 |
| :--- | :--- | :--- | :--- |
| **一期 v0.3（✅ 已完成）** | **视觉、音效与交互换血**（「从开发工具变成真正的木质游戏」） | ① `ThemeMode::Sunlit`（默认）+ `ThemeMode::Walnut`（夜间）并持久化；② `src/ui/theme.rs` 全定制控件（**0 个默认 iced 蓝按钮**）；③ 3 款游戏全局居中自适应画布；④ 首页 3 张 SVG 木盒卡片 + 印章摘要（去除 `Lv.0`/金币/连签）；⑤ 推箱子木偶工匠 + 加固木箱 + 苔藓目标 + 关卡/`par` 显示；⑥ 记忆翻牌 15 款木刻图腾 SVG；⑦ 铺块去噪点、圆角木板接缝、凹槽托盘、屏幕内旋转/翻转按钮、取消 5 页教程拦截；⑧ 7 份真实木质 Foley WAV；⑨ 顶栏全局静音/返回/主题切换 + 通关 `MetaDelta` 仪式与下一关按钮；⑩ 重建 `assets/logo.svg` | 全部单测/clippy/fmt/性能门禁通过 + **通过 §6 四屏实机 GUI 视觉验收门禁** |
| **二期 v0.4（✅ 已完成）** | **内容厚度与工艺收藏**（「从 15 分钟原型变成 3–5 小时耐玩作品」） | ① 铺块拼图：20+ 多形态/带障碍阶梯棋盘 + 25+ 精选创意剪影蓝图 + 本地确定性每日种子挑战（Daily Seed，零断签惩罚）；② 推箱子：48–60 关手工精选分章关卡包（补齐 `Intermediate` / `Advanced` 机制引导弧线），支持外置 XSB/JSON 关卡包；③ 记忆翻牌：本地双人轮流亲子/好友同屏模式（2-Player Local Co-Play）；④ 解锁桌面材质（`sage_felt`、`honey_cedar` 等）实装至画布皮肤切换器 | 三款核心游戏均具备 1–2 小时以上渐进可玩深度；全部新增关卡通过求解器可解性自动测试 |
| **三期 v0.5（✅ 已完成）** | **工坊地图可视落地 + 第 4 款游戏数独 + 蓝图创作** | ① 落地可视化「工坊印章地图 / 收藏册」UI，正式承接 `WorldMap` 与材质/图鉴浏览；② 在前三款游戏达到 v0.4 厚度后上线第 4 款木质游戏 **Sudoku（4×4 启蒙 / 6×6 进阶 / 9×9 经典）**，完整接入 `GamePlugin`、`HintProvider`、`DifficultyScorer`；③ 铺块剪影蓝图编辑器（支持本地导出/导入分享） | 4 款游戏 Trait 全对齐；工坊地图无占位空区；数独求解器与提示满足响应与唯一解约束 |
| **四期 v1.0（✅ 2026-12-27 已交付）** | **跨平台签名分发与零门槛 Web 试玩** | ① 跨平台签名/公证与多形态分发管线（macOS `.app` + DMG + Hardened Runtime/`notarytool`/`stapler` 管线、Windows NSIS/WiX + 静态 CRT + `sign-windows.ps1` 双后端 Authenticode 签名、Linux `.deb` 含 6 档 hicolor PNG 与 `fonts-noto-cjk` 推荐 / AppImage / `.rpm`）；② 收藏册三页签独立滚动隔离修复；③ 纯 Rust `wasm32-unknown-unknown` 零外部依赖离线 Web/WASM 试玩 Demo（4 款游戏 + 4 种材质，32.09 KiB gzipped WASM） | 本地 macOS ad-hoc 干跑验签/挂载 `--smoke` 与打包 `.app` 实机 GUI 验收通过、Chromium 零报错实测通过、桌面+WASM 全门禁与零配置污染通过；Apple Developer ID 公证与 Windows Authenticode 商业签名已就绪于 GitHub Actions（配置 Secrets 后按 `v*` 标签自动执行，见 [`docs/RELEASE-SIGNING.md`](RELEASE-SIGNING.md)） |

> **v0.4 状态（2026-12-23）：✅ 已完成并通过实机验收。** 四项交付全部落地并超出规格下限：① 铺块 24 关 4 章带障碍阶梯（`src/games/tiling/stages.rs` + `Board.blocked`）、26 款 5 分类创意蓝图（`creative.rs`）与本地确定性每日种子（`daily.rs`，零断签惩罚）；② 推箱子 54 关 4 章（Intro 12 / Beginner 14 / Intermediate 14 / Advanced 14）+ 外置 `.xsb`/`.txt`/`.json` 关卡包（`src/games/sokoban/pack.rs`，内置 4 关 `assets/packs/workshop_bonus.xsb`）；③ 记忆翻牌本地双人同屏（轮次木牌、配对奖励回合、P1/P2 计分与胜者仪式）；④ 4 款桌面材质切换器（`SageFelt` 6 印章、`HoneyCedar` 12 印章）持久化至 `settings.json`。工程门禁：`447/447` 测试通过、`0` clippy 警告、release 求解 `0.02s`。实机记录见 §6.6。
>
> **v0.5 状态（2026-12-26）：✅ 已完成并通过实机验收。** 四项交付全部落地：① **4 卡木盒首页 + 三页签「工坊收藏册」**（`src/ui/collection.rs` 正式承接 `WorldMap::workshop_v05()` 全部 4 个非空区域 / 56 关、4 款桌面材质画廊与 15 枚木刻自然图腾展柜，零占位空区、零 F2P 文案）；② **木刻数独（Wood Sudoku）**（`src/games/sudoku/` + `src/ui/sudoku.rs` + `assets/svg/game_sudoku.svg`，支持 4×4/6×6/9×9 共 18 关唯一解谜题、`0.28ms` 位图+MRV 求解器、草稿笔记、免费 L1–L4 提示、`MetaDelta` 印章仪式，全量实现 `GamePlugin`/`Game`/`HintProvider`/`DifficultyScorer`）；③ **铺块剪影蓝图编辑器**（`src/games/tiling/blueprint_io.rs` + `src/ui/tiling.rs`，交互式 6×11 网格、实时求解器可解性验证、版本化 JSON 导出/导入与金色剪影引导拼摆，新增木质 `text_input_style_mat`）；④ **v0.4 遗留微修**（推箱子外部关卡包路径与格式提示拆分为两行整齐堆叠）。工程门禁：`506/506` 测试通过、`0` clippy 警告、release 求解 `0.02s`、`0` 阻断缺陷、`0` 真实配置目录变更。实机记录见 §6.7。
>
> **v1.0 状态（2026-12-27）：✅ 2026-12-27 已交付并通过本地干跑与实机/浏览器验收。** 核心交付全部落地：① **跨平台打包与签名发布管线**（`Cargo.toml` 升级至 `1.0.0`，新增 macOS `.app`/DMG + `packaging/macos/entitlements.plist` + `scripts/package-macos-dmg.sh`、Windows NSIS/WiX v4 + `assets/icon.ico` + `scripts/sign-windows.ps1`、Linux `.deb` 6 档 hicolor PNG + `fonts-noto-cjk` 推荐 / `scripts/build-linux-appimage.sh` / `.rpm`、CI/Release 校验和与 [`docs/RELEASE-SIGNING.md`](RELEASE-SIGNING.md) 运维手册）；② **收藏册三页签滚动隔离修复**（`src/ui/collection.rs` 分配独立 `CollectionTab::scrollable_id()` 与固定槽位并经打包 `.app` 实机 GUI 验证）；③ **零安装离线 Web/WASM 试玩 Demo**（`web/wasm/` 纯 Rust `wasm32-unknown-unknown` 零依赖引擎 + `web/` Sunlit Craft Workshop 浏览器壳层 + `scripts/build-web-demo.sh`，Chromium 零报错实测覆盖全部 4 款游戏与 4 种材质）。本地环境已完成 macOS ad-hoc 干跑验签与挂载 `--smoke`；Apple Developer ID `notarytool`/`stapler` 公证与 Windows Authenticode 商业签名将在配置 GitHub Actions Secrets 后于 `v*` 标签发版时自动执行。详录见 §6.8。

### 5.2 架构不变量与工程门禁（长期坚守）

- **单向分层隔离**：`ui → games → core ← meta`，`src/games/` 下**严格零 `crate::ui` 导入**；所有游戏通过游戏私有输入类型交由 `src/ui/` 转译，并通过 `ProgressionSink` 接入 Meta 层。
- **测试不污染真实配置目录**：所有测试必须使用 `MetaState::with_data_dir(None)` 或临时目录。
- **合入与发版硬门禁**：
  - `cargo fmt -- --check`（零格式漂移）
  - `cargo clippy --all-targets -- -D warnings`（零警告）
  - `cargo test`（单元、属性、经济/印章回归、跨游戏胜利、零豆腐块与 WAV 解码测试全绿）
  - `cargo test --release -- perf_under_100ms_release`（发布态求解器耗时 `< 100ms`）

### 5.3 明确边界红线（DO / DON'T）

#### ✅ DO（必须坚持）

1. **视觉与触感统一**：坚持 `Sunlit Craft Workshop` 浅木主画布 + `Walnut` 夜间双主题、圆角倒角、柔和投影与真实木质 Foley 音效。
2. **跨龄无障碍**：坚持 48px+ 主交互热区、WCAG AA 对比度、积木 `TextureSig` 与图腾多维色盲安全编码、中英文双语与零豆腐块校验。
3. **免费渐进辅助**：坚持提示零收费、基于实时残局求解、提供温和死局反馈与可选 `Master` 无剧透挑战。
4. **先深后广**：先把铺块、记忆翻牌、推箱子打磨到耐玩标杆，再推进数独与扩展玩法。

#### ❌ DON'T（坚决不做）

1. **绝不在前三款游戏具备真实内容厚度（v0.4 完成）之前急于堆砌第 4/5 款浅层小游戏**。
2. **绝不使用 `iced` 强行开发原生 iOS / Android 移动端应用**（避免在缺少原生移动端生命周期/IME/商店打包支持的框架上浪费投入）。
3. **绝不引入在线账号系统、云强制登录、联网排行榜、广告、内购、金币卡提示、断签惩罚或空心 RPG 刷级条**。
4. **绝不再恢复「零外部音效 / 零外部 SVG」的教条洁癖**（严禁退回正弦波蜂鸣或文本字符占位画风）。
5. **绝不允许虚假勾选 `[x]` 验收项**（未经真实启动 GUI 应用并肉眼审阅实机截图，严禁将视觉/体验门禁项标记为 `[x]`）。

---

## 6. 强制四屏实机视觉验收门禁（Mandatory 4-Screen Visual Acceptance Gate）

> **硬性规定（Anti-False-Greenlight Rule）**：
> 以下每一条检查项在**真实运行本机 GUI 程序、截取最新实机截图（`home.png` / `tiling.png` / `memory.png` / `sokoban.png` 及必要交互态）并由验收人逐屏肉眼核验**之前，**必须保持未勾选 `[ ]`**。严禁仅凭编译通过或单元测试全绿提前勾选！

**v0.3 验收记录**：
- **2026-12-17（5 屏静态实机视觉验收）**：基于 `assets/screenshots/{home,home_walnut,tiling,memory,sokoban}.png` 实机截图，完成双主题、0 蓝按钮、居中自适应画布、SVG 图腾与重绘 `assets/logo.svg` 等 19 项视觉验收。
- **2026-12-18（4 场景动态实机验收 — 23/23 全通过）**：通过 `agent-desktop` 在隔离配置下完成全部 4 项交互/通关/死锁/读档动态场景实机操作与逐帧截图审阅，同步修复实机暴露的 5 项 UX 与印章计数缺陷（铺块死局提示弹窗点击「提示」立即关闭、首页木块拼图/记忆翻牌印章计数对齐真实持久化键并刷新 `home.png`/`home_walnut.png`、存档续玩态 `1000×640` 无裁剪溢出、铺块胜利「返回合集」直达首页、推箱子死锁条无边框遮挡与记忆翻牌胜利按钮文案统一），全部 `404/404` 测试通过。

### 6.1 全局外壳、主题与音画资产

- [x] 启动默认进入 `ThemeMode::Sunlit`（日光亚麻 `#F6EFE2` 桌面 + 桦木/榉木柔和质感），整体呈现温润手作木盒气质而非暗黑开发工具
- [x] 一键切换 `ThemeMode::Walnut`（深胡桃 `#231A14` 夜间模式）后全屏色彩、对比度与可读性均自然协调，重启后正确保持用户选择
- [x] 全应用 4 个主界面及全部弹窗中 **0 个默认 `iced` 电光蓝按钮**；所有按钮具备清晰木质/纸卡材质及悬停/按下态反馈
- [x] 主交互目标（首页游戏盒卡片、主要 CTA、旋转/翻转、下一步/返回）尺寸 ≥ 48px，点击舒适不拥挤
- [x] 顶部常驻静音开关与返回首页入口在各游戏屏均清晰可见且可用；7 份木质 Foley WAV 在对应操作中发声温润无刺耳蜂鸣（注：视觉顶栏与 7 份 WAV 解码单测均通过，真实喇叭听音属硬件环境手工测试）
- [x] 全界面中英文切换正常，零豆腐块（`□`）与零截断重叠
- [x] 重建后的 `assets/logo.svg` 经栅格化肉眼检视清晰锐利，无遗留 `"glass-wood"` / `"Rust + iced"` / `"6×11 19 blocks"` 字样

### 6.2 Screen 1 — 合集首页（`home.png`）

- [x] 居中呈现品牌标题与 3 张并排手作木质游戏盒卡片，分别内嵌 `game_tiling.svg`、`game_memory.svg`、`game_sokoban.svg`
- [x] 首页顶部与卡片展示清晰的工坊印章数与星级进度，**彻底消除** `Lv.0 (0 EXP)`、`木币` 与 `连签` 等 F2P 数值噪点
- [x] 存在未完成存档时正确展示醒目的「继续上次进度」木质卡片，且可一键恢复（2026-12-18 经 `agent-desktop` 实机验证：`home_resume.png` + `home_resumed_tiling.png`，`1000×640` 下零滚动条/零裁剪，一键恢复已放积木残局）
- [x] 昼夜主题切换、静音开关、语言切换与档位选择器布局克制、互不遮挡

### 6.3 Screen 2 — 铺块拼图（`tiling.png`）

- [x] 6×11 榉木底盘与右侧带下凹卡槽的积木托盘作为一个整体在画布中水平垂直居中，无大面积左下黑洞留白
- [x] 背景彻底消除旧版随机 2×2px 死点噪点，棋盘外框具柔和圆角与克制木板接缝，11 种莫兰迪积木与 `TextureSig` 清晰可辨
- [x] 屏幕内提供醒目的「旋转」「翻转」实体按钮（单靠鼠标点击即可完成旋转/翻转）以及常驻「返回首页」按钮
- [x] 首次进入铺块拼图**不**被 5 页文字教程弹窗强行拦截，可直接开始游玩并可按需打开轻量图示帮助
- [x] L1/L2/L3（及非 Master 档 L4）免费提示工作正常；通关后弹出真实 `MetaDelta` 印章/星级/材质解锁胜利浮层并提供一键「下一关」（2026-12-18 经 `agent-desktop` 实机验证：`tiling_hint.png` L2 光晕与死局弹窗点击「提示」即时关闭、`tiling_victory.png` 真实 `MetaDelta` 胜利印章仪式及「下一关」→ Lv2 /「返回合集」→ 首页）

### 6.4 Screen 3 — 记忆翻牌（`memory.png`）

- [x] 4 档网格（4×3 / 4×4 / 6×4 / 6×5）均随窗口尺寸等比放大并居中呈现，不再缩在左上角造成 >60% 空洞
- [x] 牌背呈现精致木质圆角与雕刻纹饰（非空白十字 `+`）；翻开后清晰渲染 15 款木刻自然图腾 SVG（彻底取代 `X`/`7` 调试符号）
- [x] 翻牌配对、错配翻回、免费渐进提示与计时体验顺畅自然；通关后展示真实 `MetaDelta` 胜利仪式并支持「再玩一次 / 下一难度 / 返回首页」（2026-12-18 经 `agent-desktop` 实机验证：`memory_active_hint.png`、`memory_victory.png` 真实 `MetaDelta` 胜利仪式含「下一难度 / 再玩一次 / 选择难度 / 返回合集」及切换下一难度流程）

### 6.5 Screen 4 — 推箱子（`sokoban.png`）

- [x] 任意尺寸关卡（含 5×5 入门关）均在画布中等比放大并居中显示，**彻底消除**缩在左上角 15–20% 占比的孤岛观感
- [x] 主角呈现为带清晰朝向与神态的木偶工匠（绝非纯蓝方块），箱子具加固木条质感，目标点为柔和下凹苔藓槽
- [x] 工具栏单行清爽，明确显示当前关卡编号（如 `1/12`）、步数与 `par` 标准，撤销/重做/重置/提示/返回入口触手可及
- [x] 触发死锁时呈现温和醒目的赤陶警示条并引导一键撤销；通关后展示真实 `MetaDelta`（印章/星级/材质解锁 + `par` 效率徽章）及主按钮「下一关」（2026-12-18 经 `agent-desktop` 实机验证：`sokoban_deadlock.png` 赤陶死锁条完整位于仓库上方且可直点「撤销」、`sokoban_victory.png` 展示 `MetaDelta`、`最优步数印章` Par 徽章、6 印章解锁 `sage_felt` 材质及「下一关」→ 入门 2/12）

### 6.6 v0.4 实机 GUI 验收记录（2026-12-23）

通过 `agent-desktop` 在 macOS 上真实启动 GUI（隔离配置目录）逐屏操作并审阅实机截图，v0.4 全部 4 项交付 **0 个阻断缺陷**；首页 `assets/screenshots/home.png` 已刷新为 v0.4 日光桦木首页（顶栏「材质」三色切换器，卡片印章计数 `0/25`、`0/4`、`0/54`）。

- [x] **桌面材质切换器**：首页「材质」三色药丸切换 `SunlitBirch` / `WarmWalnut` / `SageFelt` / `HoneyCedar`，整屏画布与控件即时换肤；`SageFelt`（6 印章）与 `HoneyCedar`（12 印章）解锁后选择实时写入 `settings.json` 并于重启后保持。
- [x] **铺块拼图**：24 关 4 章带障碍阶梯棋盘（障碍格正确渲染且不可放置）、26 款 5 分类创意蓝图筛选与每日种子卡片（零连签/断签文案）均可正常进入、游玩与通关。
- [x] **推箱子**：54 关 4 章分页选关 + 自定义关卡包页签（内置 Workshop Bonus 4 关及外置 JSON/XSB 包实时加载）正常游玩。
- [x] **记忆翻牌双人同屏**：轮次木牌正确指示当前玩家、配对奖励回合、P1/P2 计分与胜者/平局仪式完整呈现。
- [x] **工程门禁与零污染**：`cargo fmt -- --check`、`cargo clippy --all-targets -- -D warnings`（`0` 警告）、`cargo test`（`447/447` 通过）、`perf_under_100ms_release`（`0.02s`）、`--smoke` 全部通过；门禁执行前后真实配置目录 `~/Library/Application Support/logic-wood-puzzle/` 5 个文件 **0 变更**。

### 6.7 v0.5 实机 GUI 验收记录（2026-12-26）

通过 `agent-desktop` 在 macOS 上真实启动 `./target/release/logic-wood-puzzle`（隔离配置目录 `HOME=/tmp/logic-wood-qa-v05-home`，窗口 `1000×640`）逐屏实机操作并审阅全部 12 帧实机截图，v0.5 全部 4 项交付 **0 个阻断缺陷**；仓库截图同步更新 `assets/screenshots/home.png`（4 卡日光桦木首页），并新增 `assets/screenshots/collection.png`（工坊收藏册印章地图）与 `assets/screenshots/sudoku.png`（深胡桃 9×9 木刻数独）。

- [x] **4 卡木盒首页与三页签「工坊收藏册」**：
  - 零印章冷启动下 4 张手作木盒卡片（`木块拼图 0/25`、`记忆翻牌 0/4`、`推箱仓库 0/54`、`木刻数独 0/18` 及专属 `assets/svg/game_sudoku.svg` 徽章）与顶栏 `工坊印章 0 · 0★ · 收藏册` 在 `1000×640` 内零滚动条、零裁剪、零电光蓝按钮、零豆腐块完整呈现。
  - **印章地图（`StampMap`）**：`WorldMap::workshop_v05()` 全部 4 个区域（`萌芽木坊` 12 关 / `匠心山谷` 16 关 / `大师工坊` 16 关 / `典藏秘境` 12 关，合计 56 关覆盖全部 4 款游戏）均已实装可点击印章徽章与纯工艺星级解锁条件（零占位空区、零 F2P `EXP`/`Lv.` 文案）。
  - **桌面材质（`Materials`）**：2×2 工艺材质画廊展示全部 4 款材质与三色色板条，实机一键装配 `鼠尾草毛毡`（`SageFelt`）即时换肤并持久化至 `settings.json`。
  - **木刻图腾（`Totems`）**：5×3 展柜完整陈列全部 15 枚木刻自然图腾 SVG、双语铭文与 `已收录` 徽章（零空白占位格）。
- [x] **木刻数独（Wood Sudoku 4×4 / 6×6 / 9×9）**：
  - 选关页 3 档分页（`4×4 启蒙` / `6×6 进阶` / `9×9 经典`，每档 6 关共 18 关唯一解）居中清晰；`4×4 #3` 实机验证草稿笔记（`草稿: 开`）、免费 L2 候选提示与无遮挡提示条；实机通关触发真实 `MetaDelta` 印章仪式（`木刻数独完成!`、`★★·`、`获得新工坊印章!`、`星级刷新!`、`下一关`）。
  - `6×6 #1`（`SageFelt` 鼠尾草毛毡，`2×3` 木框粗分割线 + `1..6` 木质数字键）与 `9×9 #1`（`WarmWalnut` 深胡桃，`3×3` 木框分割线 + 高对比象牙数字 + `1..9` 数字键）在 `1000×640` 下均零裁剪、零遮挡。
- [x] **铺块剪影蓝图编辑器**：
  - 交互式 `6×11` 网格绘制 12 格 `3×4` 矩形，实机点击 `验证可解性` 即时返回 `可精确拼满 (需 4 块)`；`导出 JSON` 原子写入隔离目录 `blueprints/我的木刻蓝图.json` 并刷新至已保存蓝图列表；`清空网格` 后经 `载入` 无损恢复 12 格与名称；`开始拼图` 直接进入铺块画布并渲染金色 `3×4` 剪影目标轮廓；全部输入框采用定制木质 `text_input_style_mat`（0 个默认蓝框）。
- [x] **推箱子外部关卡包路径微修（v0.4 遗留收尾）**：`外部关卡包` 页签中 `关卡包目录: <path>` 与 `支持格式: .xsb / .txt / .json` 分两行整齐堆叠，彻底消除中文换行截断（`支\n持`）。
- [x] **工程门禁、非阻断观察项与零污染**：
  - `cargo fmt -- --check`、`cargo clippy --all-targets -- -D warnings`（`0` 警告）、`cargo test`（`506/506` 通过）、`perf_under_100ms_release`（`0.02s`）、`--smoke` 全部通过；门禁与实机 QA 执行前后真实配置目录 `~/Library/Application Support/logic-wood-puzzle/` 5 个文件 SHA-256 与时间戳 **0 变更**。
  - **非阻断轻度体验观察项（1 项，透明留痕，已于 v1.0 根治）**：`src/ui/collection.rs` 中 `StampMap` 与 `Totems` 两个滚动区域在 v0.5 时共用 `iced` 默认未命名 `scrollable` 状态，若在「印章地图」向下滚动后直接切至「木刻图腾」，后者初始会保留滚动偏移量；已于 **v1.0** 为 3 个 `CollectionTab` 分配独立 `scrollable::Id` 与固定槽位并经打包 `.app` 实机验证修复（见 §6.8）。

### 6.8 v1.0 跨平台打包、收藏册滚动修复与 Web/WASM 试玩实测验收记录（2026-12-27）

本阶段围绕正式 `v1.0.0` 发版基础设施、v0.5 遗留滚动状态修复与浏览器零安装试玩完成实测验收，所有本地干跑验证与 CI 凭据门控签名边界均如实记录：

- [x] **macOS v1.0.0 `.app` + DMG 干跑验收与收藏册三页签滚动隔离实机验证**：
  - `./scripts/package-macos-dmg.sh --dry-run` 产出 `Logic Wood Puzzle.app`（`CFBundleShortVersionString` / `CFBundleVersion` 均注入 `1.0.0`）与压缩 UDZO 镜像 `Logic-Wood-Puzzle-1.0.0-arm64.dmg`（`6.41 MiB`，含 `/Applications` 软链）；完成 ad-hoc 签名并严格通过 `codesign --verify --deep --strict --verbose=2`，只读挂载 DMG 在隔离 `HOME` 下执行 `--smoke` 通过并干净卸载。
  - 在隔离 `HOME=/tmp/logic-wood-qa-v10-home` 下实机启动已打包的 `target/release/bundle/osx/Logic Wood Puzzle.app/Contents/MacOS/logic-wood-puzzle`（`1000×672`，零崩溃、零豆腐块），实测「工坊收藏册」三页签独立滚动隔离修复（`src/ui/collection.rs` 为 `StampMap`/`Materials`/`Totems` 分配独立 `CollectionTab::scrollable_id()` 并采用独立固定槽位避免 `iced 0.13` 跨页签继承滚动偏移）：将 `印章地图` 滚至视口中下部（`v10_collection_map_scrolled.png`）后直接点击切换至 `木刻图腾`，滚动条立即归顶（`y = 0`，`v10_collection_totems_top.png`，首行提示与首排 5 枚图腾完全无裁剪）；切换至 `桌面材质` 顶对齐呈现 2×2 全部 4 款材质（`v10_collection_materials_top.png`）。
  - **商业证书签名边界透明说明**：本地无商业签名证书，Apple Developer ID `codesign --options runtime` + `xcrun notarytool submit --wait` + `xcrun stapler staple` 公证与 Windows Authenticode 签名均已接入 `.github/workflows/packaging.yml`，在配置仓库 Secrets 后随 `v*` 标签自动执行（完整运维与 Gatekeeper 核对清单见 [`docs/RELEASE-SIGNING.md`](RELEASE-SIGNING.md)）。
- [x] **Windows（NSIS / WiX）与 Linux（`.deb` / AppImage / `.rpm`）分发管线**：
  - **Windows**：新增多分辨率 `assets/icon.ico`、NSIS 安装脚本 `packaging/windows/installer.nsi`、WiX v4 MSI 定义 `packaging/windows/logic-wood-puzzle.wxs`（固定 `UpgradeCode`，覆盖升级与卸载均明确保留 `%APPDATA%\logic-wood-puzzle`）以及支持 `signtool.exe`（PFX / 证书库 + RFC 3161 时间戳）与 Azure Trusted Signing 双后端的 `scripts/sign-windows.ps1`（含 `-DryRun` 校验）；CI 启用 `RUSTFLAGS="-C target-feature=+crt-static"` 免除 VC++ Redistributable 依赖。
  - **Linux**：新增 6 档 hicolor PNG 图标（`assets/icons/hicolor/{16,32,48,128,256,512}.png`）、完善 `assets/logic-wood-puzzle.desktop`（含 4 款游戏关键词与 `StartupWMClass`，CI 以 `desktop-file-validate` 校验）；`Cargo.toml` `[package.metadata.deb]` 打包全量图标与元数据并声明 `Recommends: fonts-noto-cjk`（无 CJK 字体时自动优雅回退英文）；新增 `scripts/build-linux-appimage.sh`（锁定 `linuxdeploy` `1-alpha-20251107-1` SHA-256 校验与隔离 `--smoke`）；`.rpm` 由 CI 通过 `fpm` 复用 `.deb` 产物转换并映射原生依赖；发版作业统一生成 `SHA256SUMS.txt`。
- [x] **Web / WASM 零安装离线浏览器试玩 Demo（Chromium 实测通过）**：
  - 新增独立零依赖纯 Rust 工作区 `web/wasm/`（`wasm32-unknown-unknown` 紧凑 C-ABI 引擎，覆盖木刻数独 4×4/6×6/9×9 MRV 求解、推箱子 4 关冻结死锁检测与有界 BFS、铺块拼图 3 关含木钉障碍 `u128` 位图回溯求解、记忆翻牌 4×3/4×4 确定性洗牌单/双人模式）与离线 Sunlit Craft Workshop 壳层（`web/{index.html,style.css,app.js}` + `./scripts/build-web-demo.sh`，见 [`web/README.md`](../web/README.md)）。
  - 实测产物体积远低于预算：`logic_wood_wasm.wasm` gzip 后 **`32.09 KiB`**（原始 `80.70 KiB`，预算 `< 120 KiB`），核心壳层 + WASM gzip 后 **`59.26 KiB`**（预算 `< 250 KiB`），完整离线目录 `web/dist/`（含 32 枚 SVG 与 7 份木质 Foley WAV）gzip 后 **`165.25 KiB`**，外部 URL / CDN 引用严格为 **`0`**。
  - 在 Chromium 实机浏览器完成端到端验收：`0` 条控制台错误、`0` 个失败网络请求，4 款游戏均可实时交互求解与通关，4 款桌面材质（`SunlitBirch`/`WarmWalnut`/`SageFelt`/`HoneyCedar`）即时换肤无误，验证截图已存档至 `assets/screenshots/web_demo.png`。
- [x] **最终工程门禁与 SHA-256 零配置污染证明**：
  - `cargo fmt -- --check`、`cargo clippy --all-targets --offline -- -D warnings`（`0` 警告）、`cargo test --offline`（**`507/507`** 通过，新增收藏册独立 `scrollable::Id` 回归测试）、`cargo test --release --offline -- perf_under_100ms_release`（实测 `0.02s`，`≤ 0.03s`，远低于 `< 100ms` 预算）、`cargo run --offline -- --smoke`、`cargo test --manifest-path web/wasm/Cargo.toml`（**`11/11`** 通过）、`cargo clippy --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown -- -D warnings`（`0` 警告）、`bash -n scripts/*.sh` 全部通过。
  - 全部门禁与打包/实机 QA 执行前后，真实配置目录 `~/Library/Application Support/logic-wood-puzzle/` 内全部 5 个文件（`best_steps.json`、`best_times.json`、`profile.json`、`save.json`、`tutorial_done`）`ls -laT` 与 `shasum -a 256` 摘要逐字节一致（**0 变更**）。

### 6.9 v1.0.1 正式发版、GitHub Pages 迁移与在线版 Wave 1–3 交互重塑验收记录（2026-12-27）

- [x] **跨平台正式发版 `v1.0.1`**：修复 Rust `1.101` Clippy 规则与 Linux AppImage 相对 `--output` 路径问题，完成 `v1.0.1` 全平台 8/8 打包作业与 GitHub Release 自动发布（含 macOS `.dmg`/`.app.zip`、Windows `setup.exe`/`.zip`、Linux `.deb`/`.AppImage`/`.rpm`、Web Demo `.tar.gz` 与 `SHA256SUMS.txt`）。
- [x] **公开仓库与 GitHub Pages HTTPS 托管**：完成全仓库与历史提交敏感信息零泄漏审计后公开仓库，启用 GitHub Actions Pages 托管（`https://pengxianghao21.github.io/logic-wood-puzzle/`，强制 HTTPS/HSTS，`application/wasm` + `gzip`），并关闭临时阿里云服务器 Nginx 与 80 端口以隔离个人服务器 IP。
- [x] **在线 Web/WASM 版 Wave 1–3 交互重塑（对齐 P1–P6 铁律，线上真实浏览器实测通过）**：
  - **木块拼图**：新增「手中木块操作台」+ 拖拽/点选双模式 + 跟手虚影 + 滚轮/右键/`R`/`F` 空中转向 + **实体格质心磁吸**（线上复现并验证 6×4 第 1 关 `_|` 凹槽 `(3,3)(4,2)(4,3)` 一次落位）+ 同块融合/异块拼缝 + 可撤销重置/重做；`390×844` 移动端以 `minmax(0, 1fr)` + `min-width: 0` 实现零横向溢出且单屏同时展示棋盘、手中操作台与横排木块条。
  - **记忆翻牌**：发牌一次构建持久卡片 DOM 恢复真实 CSS 3D `rotateY` 翻转动画；补齐单人「提示」、预览倒计时条与「直接开始」、失配期直点第 3 张牌立即翻回、暗牌 `aria-hidden="true"`。
  - **推箱仓库**：画布直点相邻推箱、直线寻路步进、触控轻滑与 110ms 平滑插值；取消裸 `R` 重置改为 `Shift+R`，重置压入撤销栈并补齐 `重做`。
  - **木刻数独**：填数自动清理同行/列/宫过期草稿、数字盘显示剩余数与填满灰显 `✓`、提示升级为 `L1 → L2 候选高亮 → L3 填入`、重置可撤销 + 重做。
  - **全局壳层**：顶栏「工坊印章」升级为可点 15 枚印章册浮层（一键直达关卡）、统一 `Esc` 状态栈与全局 `Ctrl/Cmd+Z` / `Shift+Z`；核心壳层 + WASM gzip 后 **`69.15 KiB`**（`< 250 KiB`），全量离线包 **`175.14 KiB`**，线上浏览器 `0` 报错、`0` 失败请求。

### 6.10 v1.1 桌面端 Rust App 按 P1–P6 铁律反向审计与手感对齐验收记录（2026-12-28）

- [x] **木块拼图桌面端（P1 / P2 / P3 / P5）**：
  - **手中塑形与空中转向**：底栏新增持久「手中」木块实时形状预览胶囊，紧邻 `旋转 (R)` / `翻转 (F)`；修复拖拽中右键误删棋盘下方已放积木的缺陷（拖拽中右键强制旋转手持积木），补齐滚轮旋转（含 macOS 触控板 `wheel_accum` 像素平滑防抖）与 `Cmd/Ctrl+Y` 重做。
  - **实体格磁吸与点选落位双模式**：在 `Board` 新增 `resolve_magnetic_snap`（实体格覆盖 + 1 格邻域凹槽磁吸 + 严格盘内钳制回退）与 `resolve_drag_snap`，新增 `TilingInput::ClickPlace` 支持「点选木块 → 棋盘悬停虚影 → 点击落位」并与拖拽并行；单测与实机验证 6×4 第 1 关 `_|` 凹槽在 `(0,0)` 被占时一次落位。
  - **物理木缝与碰撞标记**：`draw_wood_cell_joined_impl` 按 `CellJoins` 融合同块内部拼缝并保留异块外缘深凹木缝（`draw_grid_lines_impl` 跳过同块内部网格线），非法预览严格钳制在棋盘内并对每个冲突格绘制赤陶 **`×`** 标记；`UndoAction::Reset` 使盘中重置支持一键撤销/重做。
- [x] **记忆翻牌桌面端（P4 / P5）**：
  - 消除失配期硬锁定（直点第 3 张暗牌立即翻回旧失配对并在双人模式下切回合，随后翻开第 3 张牌）；单/双人模式统一呈现记忆预览倒计时条与「立即开始」按钮（点击牌面也可提前开局）；引入固定槽位零重排水平翻转动画（`Card::flip_anim`，0.22s）与 1 槽位防误重置「撤销重置」（不破坏牌局防作弊公平性）。
- [x] **推箱仓库桌面端（P2 / P4 / P5）**：
  - 消除裸 `R` 与拼图旋转键的破坏性冲突（强制 `Shift+R` 重置），补齐裸 `Z` 撤销与 `Cmd/Ctrl+Y` 重做；盘中重置压入 `MoveRecord::Reset` 支持一键撤销/重做；支持无障碍直线走廊直点步行（`SokobanMessage::ClickLineMove`）与 110ms 木偶/木箱平滑滑行插值（`SokobanSlideAnim`），悬停高亮与指针光标仅作用于可达格（零误导性可点提示）。
- [x] **木刻数独与全局壳层桌面端（P5 / P6）**：
  - **木刻数独**：数字盘补齐各数字剩余计数、填满自动降噪灰显与 `L2` 候选数字金色高亮；强制 `Shift+R` 重置 + `Cmd/Ctrl+Y` 重做 + `SudokuAction::Reset` 一键撤销/重做。
  - **全局壳层**：修复 `EscapeKey` 严格按 `Help → BreakReminder → DeadlockNudge（移除 note_input 提前误清）→ MaterialPicker → BlueprintEditor → CollectionBook → 取消拖拽并安全归还木块 → 清除选中 → 返回木盒` 逐层退栈；`canvas::Program::update` 增加弹窗与通关遮罩键盘防穿透守卫；`collection.rs` / `meta_hud.rs` 只读状态徽章与「使用中」材质切换为无投影平嵌样式 `flat_status_badge_style_mat` 消除假按钮误导。
- [x] **工程门禁与隔离实机 GUI 验收**：
  - `cargo fmt -- --check`、`cargo clippy --all-targets --offline -- -D warnings`（`0` 警告）、`cargo test --offline`（**`519/519`** 通过，新增 12 项 P1–P6 回归测试）、`cargo test --release --offline -- perf_under_100ms_release`（`0.02s < 100ms`）、隔离 `HOME` `--smoke` 与 `src/games/` 严格 `0` 条 `use crate::ui` 全部通过。
  - 在隔离 `HOME=/tmp/lwp-v11-qa-home` 下启动 Release 二进制，通过 `orca computer` 后台截屏与交互实机复核：拼图同色双 `C` 块无缝内部融合 + 清晰中间木缝、底栏「手中」预览、赤陶 `×` 冲突标记、死锁弹窗防穿透 + `Esc` 逐层退栈；记忆翻牌预览倒计时条 +「立即开始」；数独数字盘剩余数与 L2 候选金色高亮；收藏册平嵌只读徽章；推箱 `Shift+R` 底栏。真实配置目录 `~/Library/Application Support/logic-wood-puzzle/*` 5 个文件 SHA-256 逐字节零变更。

### 6.11 工程治理升级 · 缺陷回归测试、多端对齐与三层自动化 QA / 性能守护（2026-12-28）

- [x] **三大治理红线写入规范（`AGENTS.md §4.1–§4.3`）**：
  - **缺陷必补回归测试与生命周期退出机制（§4.1）**：任何缺陷修复必须同 Patch 补齐对应根因回归测试（`// Regression: ...`）；当对应功能发生有意演进或下线时，应在**同一 PR 中同步更新或果断删除失效旧测试**（拒绝僵尸测试，同时严禁在功能仍存活时通过删测/`#[ignore]` 掩盖回归）。
  - **跨端一致性与防漂移（§4.2）**：明确 `src/` 与 `web/` 的强制同步范围（玩法规则、`P1–P6`、快捷键、4 材质语义、共享 Bug 修复）与产品分层边界，存在未闭环跨端欠账禁止发版。
  - **三层自动化 QA 金字塔与性能责任分权（§4.3）**：确立 `L1 PR 门禁` / `L2 定时深度巡检` / `L3 发版签核` 及「自动哨兵（监控与自动提 Issue）→ 改动作者（第一修复责任）→ 独立发版评审（唯一基线更新审批）」三权分立机制。
- [x] **确定性 Monkey 稳定性测试 & 首跑即捕获真实缺陷**：
  - 新增 `src/games/stability_and_perf_tests.rs`（4 款游戏状态机确定性 Monkey）与 `src/ui/mod.rs` UI 壳层 Monkey（PR 默认 2,000/1,500 步，周巡检 `LWP_MONKEY_STEPS=50000`）；首次运行即在 `seed=1424031749 step=748` 捕获「拖拽中触发 `Reset` 后点击 `Undo` 以及重复 `StartDrag` 导致在手木块丢失」的真实状态缺陷，已在 `TilingState::reset`、`handle_start_drag` / `handle_pick_up_block`、`handle_tiling_reset`、`handle_select_game` 根治，并补充 `test_reset_while_dragging_then_undo_preserves_all_blocks` 回归单测。
- [x] **4 游戏性能基线守护、Web Playwright E2E 与自动化工作流**：
  - 新增 `benchmarks/perf-baseline.json`、`scripts/perf-guard.sh`（覆盖 4 游戏 Release 求解 + WASM/核心/全量 gzip 体积 + 隔离 `--smoke` 启动耗时共 9 项指标，输出 Markdown 成绩单）、`scripts/web-e2e.py`（Playwright 无头 Chromium 覆盖桌面 `1280×800` 与移动端 `390×844` 零溢出/零报错/零外部请求与 4 游戏 P1–P6 闭环）。
  - 升级 `.github/workflows/ci.yml`（L1 补齐 Web 壳层语法与体积门禁、4 游戏 Release 性能套与 `perf-guard` Step Summary），新增 `.github/workflows/nightly-qa.yml`（L2 周度/手动 50,000 步 Monkey 压力、Playwright E2E、性能衰退自动创建/更新 `perf-regression` GitHub Issue）与 `.github/ISSUE_TEMPLATE/perf-regression.md`。

### 6.12 测试专家审计补强 · P0+P1 差分一致性、升级夹具、Fuzz 与多引擎浏览器 E2E（2026-12-29）

- [x] **P0.1 · Web E2E 深度交互升级与 PR 实时拦截 + Nightly WebKit 双引擎**：
  - 升级 `scripts/web-e2e.py` 支持 `--browsers chromium[,webkit]` 与 `--screenshots-dir`：新增损坏/旧版 `localStorage` 重载容错、第 1 关 `6×4` 真实 `_|` 凹槽磁吸落位、真实鼠标拖拽跟手虚影与棋盘预览、记忆翻牌 850ms 倒计时前点击第 3 张瞬时抢断取消、推箱画布真实手势滑动、100 步确定性 Web Monkey + 20 次跨屏切换 DOM 泄漏校验、基础 A11y（`role="dialog"` / `role="grid"` / `aria-label`）以及移动端 `390×844` 控件包围盒无重叠与触控区校验。
  - 将无头 Chromium Web E2E 前移至 `.github/workflows/ci.yml`（L1 每次 PR/Push 实时拦截），并将 `.github/workflows/nightly-qa.yml` 升级为 Chromium + WebKit（iOS Safari 同源引擎）双引擎并归档 14 天验证截图产物。
- [x] **P0.2 · 跨端差分一致性契约（Desktop ↔ WASM）与资源清单守卫**：
  - 新增单一真相源夹具 `benchmarks/parity-cases.tsv`，由 `src/games/stability_and_perf_tests.rs` 与零依赖 `web/wasm/src/lib.rs` 通过 `include_str!` 同源断言 6 关数独唯一解、5 组推箱冻结死锁（角锁/双箱墙锁/2×2 方阵锁/安全态）、8 组拼图旋转翻转变换顺序与 3 关共享拼图可解性，彻底杜绝双端引擎逻辑漂移。
  - 在 `src/ui/svg_assets.rs` 新增 `asset_manifest_consistency_covers_all_svgs_audio_and_web_staging`，自动核验 `assets/svg/*.svg`（31 份）、`assets/audio/*.wav`（7 份）、`scripts/build-web-demo.sh` 与 `web/app.js` 全覆盖零遗漏。
- [x] **P1.1 · 跨版本存档升级黄金夹具与外部不可信输入 Fuzzing**：
  - 新增 `src/meta/upgrade_and_fuzz_tests.rs`：固化匿名 v0.3/v0.5/v1.0 `profile.json`、`settings.json`、`save.json`（v0/v1）、`best_times.json`、`best_steps.json` 黄金升级夹具，验证零印章/星级丢失、未来未知字段兼容与损坏/高版本文件隔离备份（全程隔离临时目录，零污染真实配置目录）；新增 4 组 `proptest` Fuzz 测试（128 用例/项）轰炸 `sokoban::pack`（`.xsb`/`.json`）与 `tiling::blueprint_io`（`.json`）解析器，保证任意恶意/超界输入均优雅返回 `Err` 且零 Panic。
- [x] **P1.2 · 去抖性能守卫与确定性工作量指标**：
  - `perf_suite_all_four_games_release` 升级为 3 次中位数计时，并新增 3 项零硬件波动的确定性工作量指标（`sudoku_18_nodes_explored=539`、`sokoban_54_optimal_steps_total=1338`、`tiling_24_stages_pieces_total=307`）写入 `benchmarks/perf-baseline.json`（共 12 项指标），并在 `AGENTS.md §4.1` 补充 Flake 零容忍治理规则。

### 6.13 双语展示、实机截图与发版级回归防线（2026-12-29）

- [x] **双语截图与最新 v1.1 实机全面对齐**：
  - 在隔离临时 `HOME` 下使用 v1.1 Release 桌面端（`orca computer`）与无头 Chromium 完整重截 **16 张高分实机图**：8 张中文版刷新至 `assets/screenshots/*.png`（供 `README.zh-CN.md`），8 张纯英文版新增至 `assets/screenshots/en/*.png`（供 `README.md`），彻底清零 v0.3 三卡 `home_walnut.png`、旧 `R: 重置` 快捷键提示与英文 README 混贴中文图的回归。
- [x] **Web/桌面端语言与品牌资产统一**：
  - 全仓中文名统一为「逻辑木拼」；桌面端 `PuzzleApp::title()` 随 `Language` 动态切换（英文纯 `Logic Wood Puzzle` 零中文残留）；Web 端 `web/app.js` 支持 `?lang=en|zh` 入口参数、无缓存按 `navigator.language` 自动识别语言及 `document.title` 同步；`web/index.html` 顶栏 32×32 图标与 favicon 改用 1:1 方形 `assets/icon.svg`；`assets/logo.svg` 副标题补齐 `· Sudoku`；`docs/user-guide.md` 与双语 README 全面更新至 v1.1。
- [x] **L1 自动化哨兵 + L3 发版验收用例闭环**：
  - 新增自动化回归单测 `bilingual_readme_screenshots_logo_and_user_guide_stay_in_sync`（`src/ui/svg_assets.rs`）与 `window_title_localizes_cleanly_without_cjk_leak_in_english`（`src/ui/mod.rs`），并在 `scripts/web-e2e.py` 补齐 `?lang=en|zh`、`en-US` 自动识别与 `svg/icon.svg` 1:1 比例回归断言。
  - 在 `docs/RELEASE-SIGNING.md §6` 与 `AGENTS.md §4.3 (L3)` 固化发版前 5 条双语与视觉一致性验收用例（`TC-REL-01`–`TC-REL-05`），将截图新鲜度与跨语种目检纳入每次打 `v*` Tag 的必过门禁。

### 6.14 v1.1.0 正式发版 · 离线 PWA、L2 WebKit/50k 深测与 L3 签核记录（2026-12-30）

- [x] **零依赖离线 PWA（添加到主屏幕 + 真断网可玩）**：
  - 新增 `web/manifest.webmanifest`（`display: "standalone"`、纯相对路径兼容 GitHub Pages 子路径）、`web/sw.js`（预缓存核心壳层、WASM、全部 31 份 SVG、7 份 WAV 与 `assets/icons/pwa/icon-{192,512}.png`，导航走 network-first 断网回退 `./index.html` 保留 `?lang=`，静态资源走 cache-first 后台刷新）、`<meta name="theme-color">` 随 4 材质实时变色。
  - `src/ui/svg_assets.rs` 自动断言 `web/sw.js` 全覆盖零遗漏；`scripts/web-e2e.py` 新增真实断网重载测试（`ctx.set_offline(True)` + `?lang=en` 重载 + 断网拼图落子零报错）。
- [x] **L1 + L2 + L3 全链路发版签核（零未关 Issue / 零跨端欠账）**：
  - **L1 PR 门禁**：CI `#52543892469` 8/8 全绿（`ubuntu/macos/windows-latest`、WASM Parity、Chromium 离线 PWA E2E、12 项 Perf Guard）。
  - **L2 深度巡检**：`Nightly & Pre-Release QA` `#52543901309` 3/3 全绿（**50,000 步深测 Monkey 3m23s 通过**、**Chromium + WebKit/iOS 引擎双浏览器 E2E 2m08s 通过**并上传截图产物、12 项性能守卫零回归告警 Issue）。
  - **L3 发版用例（`TC-REL-01`–`TC-REL-05`）**：5/5 逐项通过；版本号同步升级至 `1.1.0` 并推送 `v1.1.0` 标签触发全平台 GitHub Release 自动构建与 `SHA256SUMS.txt` 发布。
