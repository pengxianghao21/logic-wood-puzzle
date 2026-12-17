# 需求文档：Logic Wood Puzzle 桌面拼图游戏

> **历史基线说明**：本文档为 v0.1 铺块拼图单品需求（保留作为合辑 §1 参考）。合辑级增量需求见 `docs/requirements-collection.md`；文中关于 **Liquid Glass 视觉风格**（需求 11.5）与早期配色已被 `docs/visual-system.md`（手绘木质视觉系统 + 暗核桃主题）取代，窗口尺寸（默认 `1000×640` / 最小 `900×600`）、四级提示与 Meta 经济及当前实际交互详见 `docs/user-guide.md` 与 `README.md`。

## 简介

基于《智木工坊·6x12 全景拼图》产品说明书，开发一款跨平台桌面拼图游戏。游戏核心为一个 6×11 的矩形底盘（注：产品说明书标注 6×12 / 72 格，但实际 19 块积木总面积为 66 格，因此实际底盘为 6×11），玩家需要将 19 块不同形状的彩色积木拖拽、旋转、翻转后填满底盘，不留空隙、不重叠。游戏支持多种难度级别（5 关阶梯闯关）和自由拼图模式，具备撤销/重做、计时器、音效反馈、游戏存档、中英文切换等功能。

## 术语表

- **Board（底盘）**: 6×11 的矩形网格区域，是积木放置的目标区域
- **Block（积木）**: 由若干单元格组成的不规则形状拼图块，共 19 块 10 种形状（含 1×1 补位块）
- **Cell（单元格）**: 底盘上的最小单位，一个正方形格子
- **Piece_Tray（积木托盘）**: 底盘右侧用于存放未放置积木的多列区域
- **Rotation（旋转）**: 将积木以 90° 为单位进行顺时针旋转
- **Flip（翻转）**: 将积木沿水平轴进行镜像翻转
- **Placement（放置）**: 将积木从托盘拖拽到底盘上某个位置的操作
- **Collision（碰撞）**: 积木放置时与已有积木重叠或超出底盘边界的情况
- **Divider（分隔尺）**: 用于限定游戏区域大小的虚拟分隔线（阶梯闯关模式）
- **Solver（求解器）**: 自动计算拼图解法的回溯算法模块
- **Snap（吸附）**: 拖拽积木时自动对齐到最近网格位置的行为

## 需求

### 需求 1：底盘渲染与管理

**用户故事：** 作为玩家，我希望看到一个清晰的网格底盘，以便我能准确地放置积木。

#### 验收标准 1

1. THE Board SHALL render a 6×11 grid with visually distinct cell boundaries and birch wood texture background
2. WHEN the Divider is active, THE Board SHALL only display the playable area defined by the Divider position (6×4, 6×6, or 6×9)
3. WHEN a Block occupies a Cell, THE Board SHALL display that Cell in the Block's assigned color with wood grain texture and 3D bevel effect (highlight on top-left, shadow on bottom-right)
4. THE Board SHALL display empty Cells in a neutral warm wood tone distinguishable from all Block colors
5. THE Board SHALL have a dark wood border frame around the active grid area

### 需求 2：积木定义与数据模型

**用户故事：** 作为开发者，我希望有一个精确的积木数据模型，以便所有 19 块积木的形状、颜色和数量都被正确表示。

#### 验收标准 2

1. THE Block data model SHALL represent each of the 10 block types (A through J plus the 1×1 filler) with their exact geometric shape as a set of Cell offsets
2. THE Block data model SHALL store the color assignment for each block type according to the specification (A=红色, B=橙色, C=黄色, D=绿色, E=青色, F=蓝色, G=紫色, H=粉色, I=原木色, J=深蓝, 补位=白色)
3. THE Block data model SHALL represent the correct quantity for each block type, totaling 19 blocks with a combined area of 66 cells (6×11)
4. THE Block data model SHALL support Rotation in 90° increments (0°, 90°, 180°, 270°) by transforming Cell offsets
5. THE Block data model SHALL support horizontal Flip by transforming Cell offsets
6. WHEN a Rotation or Flip is applied, THE Block data model SHALL produce a new set of Cell offsets that accurately reflects the geometric transformation

### 需求 3：积木拖拽操作

**用户故事：** 作为玩家，我希望能够用鼠标拖拽积木到底盘上，以便我能直观地进行拼图。

#### 验收标准 3

1. WHEN a player clicks and holds a Block in the Piece_Tray, THE system SHALL begin a drag operation showing the Block following the cursor with wood texture rendering
2. WHEN a player drags a Block over the Board, THE system SHALL display a placement preview snapped to the nearest grid position, accounting for the block's center offset relative to the cursor
3. WHEN a player releases a Block over a valid Board position, THE system SHALL place the Block on the Board at the snapped grid position
4. WHEN a player releases a Block over an invalid position (Collision or out of bounds), THE system SHALL return the Block to its original position in the Piece_Tray (preserving tray order)
5. WHEN a player left-clicks a Block already placed on the Board, THE system SHALL allow the player to pick it up and reposition it
6. WHEN a player right-clicks a Block placed on the Board, THE system SHALL remove the Block and return it to the Piece_Tray

### 需求 4：积木旋转与翻转操作

**用户故事：** 作为玩家，我希望能够旋转和翻转积木，以便我能找到正确的放置方向。

#### 验收标准 4

1. WHEN a player presses the R key while dragging a Block, THE system SHALL rotate the Block 90° clockwise and update the preview immediately
2. WHEN a player presses the F key while dragging a Block, THE system SHALL flip the Block horizontally and update the preview immediately
3. WHEN a player hovers the mouse over a placed Block on the Board and presses R, THE system SHALL rotate the Block 90° clockwise in-place (if the rotated shape fits; otherwise revert)
4. WHEN a player hovers the mouse over a placed Block on the Board and presses F, THE system SHALL flip the Block horizontally in-place (if the flipped shape fits; otherwise revert)

### 需求 5：碰撞检测与放置验证

**用户故事：** 作为玩家，我希望系统能阻止无效的积木放置，以便我不会意外地重叠积木或超出边界。

#### 验收标准 5

1. WHEN a Block is placed on the Board, THE system SHALL verify that every Cell of the Block falls within the active Board boundaries
2. WHEN a Block is placed on the Board, THE system SHALL verify that no Cell of the Block overlaps with any already-placed Block
3. WHEN a placement fails validation, THE system SHALL provide visual feedback via a red flash animation on the affected cells
4. WHILE the Divider is active, THE system SHALL treat Cells outside the Divider boundary as out-of-bounds for placement validation

### 需求 6：胜利判定

**用户故事：** 作为玩家，我希望系统能在我完成拼图时给出明确的胜利提示，以便我知道自己成功了。

#### 验收标准 6

1. WHEN all Cells within the active Board area are occupied by Blocks, THE system SHALL detect the win condition
2. WHEN the win condition is detected, THE system SHALL display a congratulatory message overlaid on the completed puzzle board (allowing the player to admire the result)
3. WHEN the win condition is detected in a level-based game mode, THE system SHALL offer the player the option to proceed to the next level alongside the completed board view

### 需求 7：游戏模式管理

**用户故事：** 作为玩家，我希望能选择不同的游戏模式和难度，以便我能根据自己的水平进行挑战。

#### 验收标准 7

1. WHEN the game starts, THE system SHALL present a mode selection screen with three options: Full Board Challenge (全盘挑战), Ladder Challenge (阶梯闯关), and Free Play (自由拼图)
2. WHEN the player selects Full Board Challenge, THE system SHALL configure the Board as a 6×11 area and provide all 19 Blocks
3. WHEN the player selects Ladder Challenge, THE system SHALL start at Level 1 (6×4 area) and allow progression through Level 2 (6×6), Level 3 (6×9), Level 4 (6×10), and Level 5 (6×11)
4. WHEN the player selects Free Play mode, THE system SHALL provide the full 6×11 Board and all 19 Blocks without win condition checking
5. WHEN a Ladder Challenge level is selected, THE system SHALL provide a subset of Blocks whose total area equals the active Board area

### 需求 8：积木托盘管理

**用户故事：** 作为玩家，我希望有一个清晰的区域展示所有可用积木，以便我能方便地选择和使用它们。

#### 验收标准 8

1. THE Piece_Tray SHALL display all available Blocks for the current game mode in a multi-column layout (3 columns) to efficiently use screen space
2. WHEN a Block is placed on the Board, THE Piece_Tray SHALL remove that Block from the tray display
3. WHEN a Block is returned from the Board (via right-click or failed placement), THE Piece_Tray SHALL add that Block back to its original position in the tray
4. THE Piece_Tray SHALL render each Block with wood texture and assigned color for easy identification

### 需求 9：游戏状态管理

**用户故事：** 作为玩家，我希望能重置当前游戏或开始新游戏，以便我能重新尝试。

#### 验收标准 9

1. WHEN the player activates the reset function, THE system SHALL remove all Blocks from the Board and return them to the Piece_Tray
2. WHEN the player activates the new game function, THE system SHALL return to the mode selection screen
3. THE system SHALL maintain the current game state (Block positions, active mode, current level) throughout gameplay

### 需求 10：求解器功能

**用户故事：** 作为玩家，我希望能在遇到困难时获得提示或查看解法，以便我能学习和进步。

#### 验收标准 10

1. WHEN the player requests a hint, THE Solver SHALL compute a valid solution for the current Board configuration and reveal the placement of one unplaced Block with a green-bordered highlight
2. WHEN the player requests a full solution, THE Solver SHALL compute and animate the placement of all remaining unplaced Blocks step by step
3. IF the Solver cannot find a valid solution for the current Board state, THEN THE Solver SHALL inform the player via a status message
4. THE Solver SHALL use a backtracking algorithm with pruning to explore Block placements efficiently, generating all unique rotation/flip variants per block type

### 需求 11：桌面应用体验

**用户故事：** 作为用户，我希望这个游戏是一个原生体验良好的桌面应用。

#### 验收标准 11

1. THE system SHALL run as a native desktop application built with Rust and the iced GUI framework, supporting macOS, Windows, and Linux
2. THE system SHALL render at a minimum resolution of 800×600 pixels with a default window size of 900×600
3. THE system SHALL support standard window operations (resize, minimize, close)
4. THE system SHALL load the system CJK font (macOS: PingFang SC, Windows: Microsoft YaHei, Linux: Noto Sans CJK SC) for proper Chinese text rendering
5. THE system SHALL use a Liquid Glass style UI with gradient background, frosted glass panels, and 3D block rendering

### 需求 12：撤销/重做功能

**用户故事：** 作为玩家，我希望能撤销和重做操作，以便我能自由尝试不同的放置方案。

#### 验收标准 12

1. WHEN the player presses Ctrl+Z (macOS: Cmd+Z), THE system SHALL undo the last placement or removal operation
2. WHEN the player presses Ctrl+Shift+Z (macOS: Cmd+Shift+Z), THE system SHALL redo the last undone operation
3. THE system SHALL maintain separate undo and redo stacks that track Place and Remove operations
4. WHEN a new placement is made, THE system SHALL clear the redo stack

### 需求 13：计时器与最佳成绩

**用户故事：** 作为玩家，我希望能看到完成拼图的用时和最佳成绩，以便我能挑战自己。

#### 验收标准 13

1. WHEN a game starts, THE system SHALL start a timer that displays elapsed time in MM:SS format
2. WHEN the player completes a puzzle, THE system SHALL record the completion time and update the best time if it is a new record
3. THE system SHALL persist best times per game mode to local storage
4. THE system SHALL display the current mode's best time alongside the timer during gameplay

### 需求 14：音效反馈

**用户故事：** 作为玩家，我希望有音效反馈，以便我能通过听觉感知操作结果。

#### 验收标准 14

1. WHEN a Block is successfully placed on the Board, THE system SHALL play a short ascending tone
2. WHEN a Block placement fails, THE system SHALL play a low error tone
3. WHEN the player wins, THE system SHALL play an ascending arpeggio
4. THE system SHALL provide a toggle button to enable/disable sound effects
5. THE system SHALL synthesize audio programmatically using sine waves (no external audio files required)

### 需求 15：游戏状态持久化

**用户故事：** 作为玩家，我希望退出游戏后能继续上次的进度。

#### 验收标准 15

1. WHEN the player exits to the main menu, THE system SHALL automatically save the current game state
2. WHEN a saved game exists, THE system SHALL display a "Continue" button on the mode selection screen
3. THE system SHALL save and restore: game mode, board state, tray blocks, elapsed time, and language preference

### 需求 16：多语言支持

**用户故事：** 作为玩家，我希望能在中英文之间切换界面语言。

#### 验收标准 16

1. THE system SHALL support Chinese and English interface languages
2. WHEN the player clicks the language toggle button, THE system SHALL switch all UI text to the other language
3. WHEN no CJK font is available, THE system SHALL automatically default to English

### 需求 17：游戏统计与帮助

**用户故事：** 作为玩家，我希望能看到游戏统计信息和快捷键帮助。

#### 验收标准 17

1. THE system SHALL display a block counter showing placed/remaining count and area progress
2. THE system SHALL track and display attempt count and hint usage count per game session
3. WHEN the player presses H, THE system SHALL toggle a keyboard shortcuts help panel
4. THE help panel SHALL list all available keyboard shortcuts and mouse operations

### 需求 18：分层提示系统

**用户故事：** 作为玩家，我希望提示功能是渐进式的，不会一次性显示完整答案，保留思考乐趣。

#### 验收标准 18

1. WHEN the player clicks the Hint button for the first time, THE system SHALL highlight a recommended area on the board (Level 1: area hint)
2. WHEN the player clicks the Hint button a second time (with existing hint), THE system SHALL show the block type/color in the recommended area (Level 2: type hint)
3. WHEN the player clicks the Hint button a third time, THE system SHALL show the exact placement position (Level 3: position hint, original behavior)
4. WHEN the player starts dragging or places a block, THE hint level SHALL reset to 0

### 需求 19：新手教程

**用户故事：** 作为新手玩家（尤其是儿童），我希望首次启动时有引导教程，帮助我学会基本操作。

#### 验收标准 19

1. WHEN the application launches for the first time, THE system SHALL display a 5-step tutorial (Welcome → Rotate → Remove → Hint → Ready)
2. EACH tutorial step SHALL display a clear instruction text in the current language
3. THE player SHALL be able to skip the tutorial at any step
4. WHEN the tutorial is completed or skipped, THE system SHALL persist a flag (tutorial_done) to prevent re-showing
5. THE system SHALL proceed to the mode selection screen after tutorial completion

### 需求 20：游戏时长提醒

**用户故事：** 作为家长，我希望游戏能提醒孩子适时休息，保护视力。

#### 验收标准 20

1. WHEN the player has been playing for 30 minutes continuously, THE system SHALL display a break reminder overlay
2. THE break reminder SHALL display a friendly message encouraging the player to rest
3. THE player SHALL be able to dismiss the reminder and continue playing
4. AFTER dismissal, THE system SHALL reset the timer and remind again after another 30 minutes

### 需求 21：简化工具栏

**用户故事：** 作为玩家，我希望游戏界面简洁，核心操作容易找到。

#### 验收标准 21

1. THE main toolbar SHALL contain only 4 buttons: Undo, Redo, Hint, Settings
2. EACH button SHALL display a Unicode icon alongside its text label
3. WHEN the player clicks the Settings button, THE system SHALL toggle a collapsible panel containing secondary functions (Reset, New Game, Solve, Sound, Language, Help)
