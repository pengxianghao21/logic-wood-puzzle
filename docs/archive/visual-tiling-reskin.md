# 铺块游戏重皮 Spec — 玻璃 → 木质（Rust Dev 实现参考）

> 派生自 `docs/visual-system.md`（master 木质视觉系统）。所有令牌（色/px/ms/缓动）定义见 master，本文件只给映射与实现细节。
> 状态：**已落地**（`src/ui/draw.rs`、`src/ui/mod.rs`、`src/games/tiling/block.rs`、`src/games/tiling/animation.rs` 已完成从「Liquid Glass」到「带纹理手绘木质 + 暗核桃主题」的重皮与验收）。
> 路径说明：架构重构后原 `src/block.rs` / `src/game/*` 已迁移至 `src/games/tiling/{block,state,animation}.rs`。

---

## 0. 函数映射总览（最终落地名称）

| 现状（glass） | 落地函数名（wood） | 文件 |
|---|---|---|
| `draw_glass_cell` | `draw_wood_cell` | `src/ui/draw.rs` |
| `draw_glass_background` | `draw_wood_background` | `src/ui/draw.rs` |
| `draw_glass_panel` | `draw_wood_panel` | `src/ui/draw.rs` |
| `draw_board_cells` | `draw_board_cells`（内部调用 `draw_wood_cell`） | `src/ui/draw.rs` |
| `draw_grid_lines` | `draw_grid_lines`（网格线换暖暗木色 `GRID_COLOR`） | `src/ui/draw.rs` |
| `draw_invalid_flash` | `draw_invalid_flash`（暖赤陶 `#D9614F` 脉冲） | `src/ui/draw.rs` |
| `draw_hint_highlight` | `draw_hint_highlight`（暖木系分层提示色） | `src/ui/draw.rs` |
| `draw_drag_preview` | `draw_drag_preview`（木质阴影 + `draw_wood_cell`） | `src/ui/draw.rs` |
| `draw_tray` | `draw_tray`（动态高度木托盘 + `draw_wood_cell`） | `src/ui/draw.rs` |
| `draw_creative_pattern` | `draw_creative_pattern`（青色 `#4FA8A0` 目标格） | `src/ui/draw.rs` |
| `draw_place_animation` | `draw_place_animation`（8 帧暖光回弹） | `src/ui/draw.rs` |
| `draw_win_particles` | `draw_win_feedback`（三阶段 36 帧通关反馈 + 角落生灵） | `src/ui/draw.rs` |

文件头注释 `draw.rs:1` `// UI 绘制子模块：Liquid Glass 风格渲染函数` → `// UI 绘制子模块：木质手绘风格渲染函数`。
`mod.rs:2` `// 设计风格：macOS Liquid Glass ...` → `// 设计风格：带纹理手绘木质美学 ...`。

---

## 1. `mod.rs:39-88` 常量替换（冷玻璃 → 暖木）

```rust
// === 木质配色（替换 Liquid Glass 配色） ===
/// 应用背景渐变起始色（暗木工坊顶）
pub(super) const BG_TOP: Color = Color { r: 0.227, g: 0.137, b: 0.094, a: 1.0 };  // #3A2318
/// 应用背景渐变结束色（更深木工坊底）
pub(super) const BG_BOTTOM: Color = Color { r: 0.165, g: 0.086, b: 0.043, a: 1.0 }; // #2A160B
/// 底盘外框木色（凸起，复用 logo #wood 中段）
pub(super) const WOOD_FRAME: Color = Color { r: 0.482, g: 0.294, b: 0.165, a: 1.0 }; // #7B4B2A
/// 底盘玩面凹陷底色
pub(super) const WOOD_RECESS: Color = Color { r: 0.361, g: 0.227, b: 0.133, a: 1.0 }; // #5C3A22
/// 底盘玩面 inset overlay（上漆半透白，复用 logo #board）
pub(super) const WOOD_INSET: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.27 }; // 白 0.42→0.12 均值
/// 空格凹陷色
pub(super) const CELL_EMPTY_COLOR: Color = Color { r: 0.290, g: 0.184, b: 0.118, a: 0.85 }; // #4A2F1E
/// 网格线（暗木纹）
pub(super) const GRID_COLOR: Color = Color { r: 0.180, g: 0.102, b: 0.071, a: 0.45 }; // #2E1A12
/// 暖色木纹线
pub(super) const GRAIN_WARM: Color = Color { r: 0.957, g: 0.757, b: 0.518, a: 0.16 }; // #F4C184
/// 暗色木纹线
pub(super) const GRAIN_DARK: Color = Color { r: 0.180, g: 0.102, b: 0.071, a: 0.18 }; // #2E1A12
/// 面板投影色
pub(super) const SHADOW_COLOR: Color = Color { r: 0.165, g: 0.086, b: 0.043, a: 0.24 }; // #2A160B
/// 托盘底色
pub(super) const TRAY_BG: Color = Color { r: 0.420, g: 0.267, b: 0.161, a: 1.0 }; // #6B4429
```

`PANEL_BG` / `PANEL_BORDER` 删除（被 `WOOD_FRAME` / `WOOD_RECESS` 取代）。`draw.rs:11-13` 的 import 同步更新。

---

## 2. `src/games/tiling/block.rs` 积木色校准 + 纹理签名

```rust
/// 获取积木颜色（木质校准色，见 docs/visual-system.md §2.2）
pub fn color(block_type: BlockType) -> Color {
    match block_type {
        BlockType::A => Color::from_rgb(0.851, 0.380, 0.310), // #D9614F terracotta
        BlockType::B => Color::from_rgb(0.878, 0.541, 0.235), // #E08A3C amber
        BlockType::C => Color::from_rgb(0.910, 0.769, 0.290), // #E8C44A honey
        BlockType::D => Color::from_rgb(0.435, 0.682, 0.353), // #6FAE5A sage
        BlockType::E => Color::from_rgb(0.310, 0.659, 0.627), // #4FA8A0 teal
        BlockType::F => Color::from_rgb(0.302, 0.486, 0.769), // #4D7CC4 cobalt
        BlockType::G => Color::from_rgb(0.573, 0.408, 0.753), // #9268C0 amethyst
        BlockType::H => Color::from_rgb(0.878, 0.541, 0.659), // #E08AA8 rose
        BlockType::I => Color::from_rgb(0.753, 0.576, 0.353), // #C0935A natural
        BlockType::J => Color::from_rgb(0.227, 0.353, 0.549), // #3A5A8C navy
        BlockType::Filler => Color::from_rgb(0.910, 0.878, 0.816), // #E8E0D0 ivory
    }
}
```

**纹理签名**（色盲冗余编码，见 master §2.3，最终落地于 `src/games/tiling/block.rs`；原草案中 D/E 曾误写为重复签名，现已对齐为 11 种两两不同的 `GrainDirection × knots × NotchPos` 组合）：

```rust
pub enum GrainDirection { Horizontal, Vertical, Diagonal }
pub enum NotchPos { None, TopLeft, BottomRight }

pub struct TextureSig {
    pub grain: GrainDirection, // 木纹方向
    pub knots: u8,             // 0, 1, or 2 knot dots
    pub notch: NotchPos,       // 角刻痕
}

impl Block {
    pub fn texture_sig(block_type: BlockType) -> TextureSig {
        match block_type {
            BlockType::A      => TextureSig { grain: GrainDirection::Horizontal, knots: 0, notch: NotchPos::None },
            BlockType::B      => TextureSig { grain: GrainDirection::Vertical,   knots: 0, notch: NotchPos::None },
            BlockType::C      => TextureSig { grain: GrainDirection::Diagonal,   knots: 0, notch: NotchPos::None },
            BlockType::D      => TextureSig { grain: GrainDirection::Horizontal, knots: 1, notch: NotchPos::None },
            BlockType::E      => TextureSig { grain: GrainDirection::Vertical,   knots: 1, notch: NotchPos::None },
            BlockType::F      => TextureSig { grain: GrainDirection::Diagonal,   knots: 1, notch: NotchPos::None },
            BlockType::G      => TextureSig { grain: GrainDirection::Horizontal, knots: 2, notch: NotchPos::None },
            BlockType::H      => TextureSig { grain: GrainDirection::Vertical,   knots: 2, notch: NotchPos::None },
            BlockType::I      => TextureSig { grain: GrainDirection::Diagonal,   knots: 2, notch: NotchPos::None },
            BlockType::J      => TextureSig { grain: GrainDirection::Horizontal, knots: 0, notch: NotchPos::TopLeft },
            BlockType::Filler => TextureSig { grain: GrainDirection::Vertical,   knots: 0, notch: NotchPos::TopLeft },
        }
    }
}
```

> 11 类型的 `(grain, knots, notch)` 元组两两不同，已由 `src/games/tiling/block.rs` 单元测试锁定。

---

## 3. `draw_wood_background`（替换 `draw_glass_background`）

- 40 段插值起止色：`BG_TOP`(#3A2318) → `BG_BOTTOM`(#2A160B)。删除现状白色噪点（`draw.rs:101-110`）——暗木背景上白点像灰尘。
- 新增**水平木板缝**：每 80px 一条 `#2A160B` @ 0.30、宽 1px 横线，错缝处加 2px 短竖缝。模拟工坊木墙板。
- 可选：极淡 grain 暖纹 2 条横贯，`GRAIN_WARM` 全宽。

---

## 4. `draw_wood_panel`（替换 `draw_glass_panel`）

底盘面板 = 木质外框 + 凹陷玩面 + inset overlay + 软投影。`draw.rs:114-132` 重写：

1. **软投影**：在 `(x-pad, y-pad)` 外扩 `pad+4` 处填 `SHADOW_COLOR`（`#2A160B`@0.24），偏移 (0,+6)。多层递减 alpha 模拟 blur（3 层：0.24/0.12/0.06，各偏移 +4/+8/+12）。
2. **外框**：`fill_rectangle` 木色 `WOOD_FRAME`(#7B4B2A)，圆角 28（canvas 用直角近似，或 `canvas::Path::rounded_rectangle` 若可用）。左上高光边 2px `#B9783E`@0.5，右下阴影边 2px `#3A2318`@0.4。
3. **玩面凹陷**：内缩 `pad` 后填 `WOOD_RECESS`(#5C3A22)。左上阴影边 1.5px `#2A160B`@0.4（凹陷感），右下高光边 1px `#F4C184`@0.15。
4. **inset overlay**：玩面上叠 `WOOD_INSET`（白@0.27）模拟上漆半透。
5. **grain**：玩面内画 3–5 条 `GRAIN_WARM` 水平贝塞尔 + 2–3 条 `GRAIN_DARK`，LCG seed 固定复现。

---

## 5. `draw_wood_cell`（替换 `draw_glass_cell`）— 核心

`draw.rs:16-81` 重写。积木单元格 = 本色 + bevel + grain + 纹理签名。

1. **底色**：`fill_rectangle` 本体积木色，inset 1.0，圆角 5。
2. **上半提亮**（模拟木块受光）：上半 55% 填 `base+12%亮度`@0.55（保留现状 `draw.rs:32-39` 的 lighter 法，改 alpha）。**删除**白色高光条（`draw.rs:42-43`，那是玻璃反射）与内部 gloss 线（`draw.rs:71-80`，玻璃折射）。
3. **bevel**：左上高光边 1px `#F4C184`@0.5；右下阴影边 1px `#2E1A12`@0.30。（保留现状 `draw.rs:46-69` 的 stroke 结构，换色标。）
4. **grain**：按 `TextureSig.grain` 画 1–2 条 `GRAIN_WARM` 线（水平/沿L/十字/T/折/Z/放射/U/点）。
5. **knot**：按 `knots` 数画 `#2E1A12`@0.22 小椭圆（r=1.5–2.5）于类型特征位置（A 居中、B 均布、F 交点、H 凸点、J U底…）。
6. **notch**：按 `NotchKind` 在外角/折点画 2px `#2E1A12`@0.30 短刻痕。

> 纹理签名是色盲安全的视觉锁——review 时逐型核对，缺一即 🔴。

---

## 6. `draw_wood_grid`（替换 `draw_grid_lines`）

`draw.rs:156-176`：网格线色 `GRID_COLOR`(#2E1A12@0.45)，宽 0.5 不变。凹陷玩面上的暗线即木格缝。

---

## 7. `draw_wood_invalid_flash`（替换 `draw_invalid_flash`）

`draw.rs:179-191`：闪烁色从纯红 `(1.0,0.15,0.15)` 改 `#D9614F` (0.851,0.380,0.310)，alpha 曲线不变（`draw.rs:181`）。语义色见 master §2.5。

---

## 8. `draw_wood_hint`（替换 `draw_hint_highlight`）

`draw.rs:195-260`。三层提示色换暖系，加 200ms 淡入（master §4）：

| Level | 填充 | 边框 |
|---|---|---|
| L1 区域 | `#E8C44A`@0.18 | `#E8A33C`@0.40，宽 1.5 |
| L2 类型 | 本体积木色@0.25 | 本体积木色@0.50，宽 2.0 |
| L3 位置 | 本体积木色@0.45 | `#6FAE5A`@0.80，宽 2.0 |

> 现状 L3 边框是绿 `(0.2,0.8,0.4)`（`draw.rs:247`）——改 `#6FAE5A` sage。L1 区域色现状绿 `(0.4,0.8,0.5)`（`draw.rs:204`）——改 `#E8C44A` honey。淡入需在 `CanvasState` 加 `hint_alpha` 帧计数，`Tick` 推进。

---

## 9. `draw_wood_drag`（替换 `draw_drag_preview`）

`draw.rs:263-312`：
- 吸附预览：有效用积木色@0.35（不变）；无效用 `#D9614F`@0.30（换 `1.0,0.2,0.2`）。
- 跟随积木投影：`#2A160B`@0.18（换 `0,0,0,0.15`），偏移 (0,+3) 保留。
- 本体：`draw_wood_cell`@0.75 alpha。

---

## 10. `draw_wood_tray`（替换 `draw_tray`）

`draw.rs:315-336`：
- 托盘底 `TRAY_BG`(#6B4429) 圆角面板，标题文字 `#F4E8D5` cream（换 `0.4,0.42,0.48`）。
- 每块积木背槽：`#3A2318` 凹陷矩形（左上阴影/右下高光），积木用 `TRAY_CELL_SIZE` 的 `draw_wood_cell`。
- 托盘积木 grain 按类型缩放绘制（小尺寸下 knot/notch 简化为 1px 点/线，保可辨）。

---

## 11. `draw_wood_creative`（替换 `draw_creative_pattern`）

`draw.rs:339-358`：目标格色 `#4FA8A0`(teal)@0.35（换 `0.3,0.7,0.9`），边框 `#4FA8A0`@0.50（换 `0.3,0.6,0.85`）。

---

## 12. `draw_wood_place_anim`（替换 `draw_place_animation`）

`draw.rs:361-386`：glow 色用积木本色（已如此），时长 8 帧≈133ms 保留。可选换 `ease_out_back` 缓动（master §4）。

---

## 13. `draw_wood_win` + 通关反馈（替换 `draw_win_particles` + 新增）

`draw.rs:389-402` 扩展为 600ms 三段通关反馈（master §4）：

### 13.1 暖色呼吸 overlay（新增，0–200ms）
在底盘玩面区域叠 `#E8A33C` 矩形，alpha `0 → 0.25`（ease_out），frame 计数 0–12。需在 `WinAnimation`（`animation.rs:73`）加 `phase: u8` 或 `frames_total: u32`。

### 13.2 木屑/光点粒子（替换粒子绘制，200–500ms）
- 现状粒子是方块（`draw.rs:395-399`）。改为两类混合：
  - **木屑**：小旋转矩形（4×2px），色 `#C0935A`/`#7B4B2A`，向上飘 + 旋转 + 重力衰减。
  - **光点**：圆/小方 3px，色 `#E8C44A`/`#E8A33C`，向上飘 + 闪烁。
- `Particle`（`src/games/tiling/animation.rs`）含 `kind: ParticleKind`（`WoodShaving` / `Sparkle`）与 `rotation: f32`。`spawn_win_particles`（`src/games/tiling/state.rs`）按 60% 木屑（30 个）/ 40% 光点（20 个）生成。

### 13.3 角落生灵剪影睁眼（新增，500–600ms）
底盘四角各一木质生灵剪影（猫头鹰/木灵），默认沉睡（暗剪影 `#2A160B`，无眼）。胜利时两枚 `#E8C44A` 眼点淡入 + 1 次眨眼。

**SVG 方向**（Rust Dev 用 `iced::svg` widget 叠加于 canvas 角落，需开 `svg` feature）：

```svg
<!-- dormant.svg（沉睡态，viewBox 0 0 48 48） -->
<svg viewBox="0 0 48 48" xmlns="http://www.w3.org/2000/svg">
  <path d="M8 40 C6 30, 10 18, 24 16 C38 18, 42 30, 40 40 C36 44, 12 44, 8 40Z"
        fill="#2A160B" opacity="0.85"/>
  <!-- 沉睡：闭眼弧 -->
  <path d="M16 28 Q20 26 24 28 M24 28 Q28 26 32 28"
        stroke="#2A160B" stroke-width="1.5" fill="none" stroke-linecap="round"/>
</svg>

<!-- awakened.svg（苏醒态） -->
<svg viewBox="0 0 48 48" xmlns="http://www.w3.org/2000/svg">
  <path d="M8 40 C6 30, 10 18, 24 16 C38 18, 42 30, 40 40 C36 44, 12 44, 8 40Z"
        fill="#2A160B" opacity="0.85"/>
  <!-- 睁眼：两枚光点 -->
  <circle cx="20" cy="27" r="2.2" fill="#E8C44A"/>
  <circle cx="28" cy="27" r="2.2" fill="#E8C44A"/>
</svg>
```

> 若 `svg` feature 暂未开，Rust Dev 可在 canvas 用 path 画剪影 + 眼点圆，作为 fallback。剪影是通关情绪锚点，不可省略。

---

## 14. `mod.rs` 视图文字色令牌化

`view_mode_selection` / `view_playing` / `view_won` 等多处硬编码冷灰文字色（如 `mod.rs:585,631,715,817`），木质化后背景变深，须改：

| 现状 | 新 | 令牌 |
|---|---|---|
| `(0.2,0.22,0.28)` 标题 | `#F4E8D5` cream | `text-cream` |
| `(0.3,0.32,0.38)` 正文 | `#F4E8D5` | `text-cream` |
| `(0.45,0.47,0.52)` 次要 | `#C9B89A` | `text-meta-light` |
| `(0.5,0.52,0.56)` caption | `#8B6B4A` | `text-meta` |
| `(0.85,0.25,0.25)` 错误 | `#E08A6A` (terracotta 提亮) | `text-error` |
| `(0.18,0.55,0.34)` 胜利 | `#8FC97A` (sage 提亮) | `text-success` |

按钮样式建议：木质按钮 = `WOOD_FRAME` 底 + cream 文字 + 左上高光/右下阴影边，hover 上浮 1px。iced `button::Style` 自定义。

帮助/休息弹窗（`mod.rs:847-903`）：白底 `rgba(1,1,1,0.92)` → 象牙木面板 `#E8E0D0`@0.95 + 木边框 `#7B4B2A` + 软投影。

---

## 15. 验收（已落地清单）

- [x] `src/ui/draw.rs` 无 `glass` 残留（函数名/注释/变量）。
- [x] `src/ui/mod.rs` 配色令牌全部替换为暗木/暖木体系，并启用 `iced::Theme::Dark` + 暗木页面与弹窗背景。
- [x] 11 积木类型在木质底上色+纹理双编码两两唯一（`GrainDirection × knots × NotchPos`）。
- [x] 视图文字色令牌化，深木面上 `TEXT_CREAM` 对比度达标。
- [x] 通关反馈三段齐全（overlay / 木屑与光点粒子 / 角落生灵睁眼，canvas 路径实现）。
- [x] `src/games/tiling/block.rs` 纹理签名唯一性测试通过。
- [x] `cargo fmt -- --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test`（315 passed）零回归。
- [x] 功能零回归：放置/旋转/翻转/撤销/提示/求解/存档/创意模式全正常。

严重度：🔴 = 色盲安全缺失/功能回归/通关反馈缺失；🟡 = 色标偏差/纹理签名漏；🟢 = 像素级微调。
