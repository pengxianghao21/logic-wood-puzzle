// 多语言支持 — 类型安全的 i18n key

use super::state::LadderLevel;
use crate::core::Language;

/// 多语言 key（编译期类型安全，避免字符串拼写错误）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum I18nKey {
    Title,
    SelectMode,
    FullBoard,
    Ladder,
    FreePlay,
    Reset,
    NewGame,
    Hint,
    Solution,
    Undo,
    Redo,
    NextLevel,
    Congrats,
    Tray,
    NoSolution,
    BoardFull,
    Controls,
    FullChallenge,
    Free,
    BestTime,
    LangToggle,
    Continue,
    SoundOn,
    SoundOff,
    PlacedCount,
    Remaining,
    Attempts,
    HintsUsed,
    HelpTitle,
    HelpContent,
    Creative,
    SelectPattern,
    CreativeComplete,
    Back,
    BreakReminder,
    BreakContinue,
    TutorialWelcome,
    TutorialRotate,
    TutorialRemove,
    TutorialHint,
    TutorialReady,
    TutorialNext,
    TutorialSkip,
    SaveCorrupted,
    SaveVersionUnsupported,
    Solving,
    Cancel,
    SolveCancelled,
    DeadEndSprout,
    DeadEndArtisan,
    DeadEndMaster,
    NudgeSprout,
    NudgeArtisan,
    HintL1,
    HintL2,
    HintDisabled,
    HintDowngraded,
    NudgeDismiss,
    SelectGame,
    Levels,
    BackToHome,
    Settings,
    Rotate,
    Flip,
    BackToModes,
    NextStage,
    ThemeSunlit,
    ThemeWalnut,
    NewStamp,
    StampImproved,
    MaterialUnlocked,
    // v0.4 stages, daily challenge, and creative categories
    DailyChallenge,
    DailySubtitle,
    DailyComplete,
    Stages,
    StageProgress,
    Obstacles,
    ChapterBasics,
    ChapterChamfered,
    ChapterPegged,
    ChapterMaster,
    CategoryAll,
    CategoryNature,
    CategoryAnimals,
    CategoryArchitecture,
    CategoryVehicles,
    CategoryWorkshop,
}

/// 多语言字符串表
pub struct I18n;

impl I18n {
    pub fn t(lang: &Language, key: I18nKey) -> &'static str {
        use I18nKey::*;
        use Language::*;
        match (lang, key) {
            (Chinese, Title) => "益智木质拼图",
            (English, Title) => "Logic Wood Puzzle",
            (Chinese, SelectMode) => "选择游戏模式",
            (English, SelectMode) => "Select Game Mode",
            (Chinese, FullBoard) => "全盘挑战 (6x11)",
            (English, FullBoard) => "Full Board (6x11)",
            (Chinese, Ladder) => "阶梯闯关",
            (English, Ladder) => "Ladder Challenge",
            (Chinese, FreePlay) => "自由拼图",
            (English, FreePlay) => "Free Play",
            (Chinese, Reset) => "重置",
            (English, Reset) => "Reset",
            (Chinese, NewGame) => "新游戏",
            (English, NewGame) => "New Game",
            (Chinese, Hint) => "提示",
            (English, Hint) => "Hint",
            (Chinese, Solution) => "解法",
            (English, Solution) => "Solve",
            (Chinese, Undo) => "撤销",
            (English, Undo) => "Undo",
            (Chinese, Redo) => "重做",
            (English, Redo) => "Redo",
            (Chinese, NextLevel) => "下一关",
            (English, NextLevel) => "Next Level",
            (Chinese, Congrats) => "恭喜你完成拼图!",
            (English, Congrats) => "Congratulations! Puzzle Complete!",
            (Chinese, Tray) => "积木托盘",
            (English, Tray) => "Block Tray",
            (Chinese, NoSolution) => "当前布局无法完成，请尝试调整已放置的积木",
            (English, NoSolution) => "No solution found. Try rearranging placed blocks.",
            (Chinese, BoardFull) => "底盘已满",
            (English, BoardFull) => "Board is full",
            #[cfg(target_os = "macos")]
            (Chinese, Controls) => "R: 旋转  F: 翻转  右键: 移除积木  Cmd+Z: 撤销",
            #[cfg(not(target_os = "macos"))]
            (Chinese, Controls) => "R: 旋转  F: 翻转  右键: 移除积木  Ctrl+Z: 撤销",
            #[cfg(target_os = "macos")]
            (English, Controls) => "R: Rotate  F: Flip  Right-click: Remove  Cmd+Z: Undo",
            #[cfg(not(target_os = "macos"))]
            (English, Controls) => "R: Rotate  F: Flip  Right-click: Remove  Ctrl+Z: Undo",
            (Chinese, FullChallenge) => "全盘挑战",
            (English, FullChallenge) => "Full Board",
            (Chinese, Free) => "自由拼图",
            (English, Free) => "Free Play",
            (Chinese, BestTime) => "最佳",
            (English, BestTime) => "Best",
            (Chinese, LangToggle) => "EN",
            (English, LangToggle) => "中文",
            (Chinese, Continue) => "继续游戏",
            (English, Continue) => "Continue",
            (Chinese, SoundOn) => "音效: 开",
            (English, SoundOn) => "Sound: ON",
            (Chinese, SoundOff) => "音效: 关",
            (English, SoundOff) => "Sound: OFF",
            (Chinese, PlacedCount) => "已放置",
            (English, PlacedCount) => "Placed",
            (Chinese, Remaining) => "剩余",
            (English, Remaining) => "Left",
            (Chinese, Attempts) => "尝试",
            (English, Attempts) => "Tries",
            (Chinese, HintsUsed) => "提示",
            (English, HintsUsed) => "Hints",
            (Chinese, HelpTitle) => "快捷键说明",
            (English, HelpTitle) => "Keyboard Shortcuts",
            #[cfg(target_os = "macos")]
            (Chinese, HelpContent) => {
                "R: 旋转积木  F: 翻转积木\n右键: 移除积木到托盘\nCmd+Z: 撤销  Cmd+Shift+Z: 重做\nH: 显示/隐藏此帮助"
            }
            #[cfg(not(target_os = "macos"))]
            (Chinese, HelpContent) => {
                "R: 旋转积木  F: 翻转积木\n右键: 移除积木到托盘\nCtrl+Z: 撤销  Ctrl+Shift+Z: 重做\nH: 显示/隐藏此帮助"
            }
            #[cfg(target_os = "macos")]
            (English, HelpContent) => {
                "R: Rotate  F: Flip\nRight-click: Remove block\nCmd+Z: Undo  Cmd+Shift+Z: Redo\nH: Toggle this help"
            }
            #[cfg(not(target_os = "macos"))]
            (English, HelpContent) => {
                "R: Rotate  F: Flip\nRight-click: Remove block\nCtrl+Z: Undo  Ctrl+Shift+Z: Redo\nH: Toggle this help"
            }
            (Chinese, Creative) => "创意拼图",
            (English, Creative) => "Creative Mode",
            (Chinese, SelectPattern) => "选择图案",
            (English, SelectPattern) => "Select Pattern",
            (Chinese, CreativeComplete) => "图案完成!",
            (English, CreativeComplete) => "Pattern Complete!",
            (Chinese, Back) => "返回",
            (English, Back) => "Back",
            (Chinese, BreakReminder) => "你已经玩了30分钟啦，休息一下眼睛吧~",
            (English, BreakReminder) => "You've been playing for 30 minutes. Time for a break!",
            (Chinese, BreakContinue) => "继续游戏",
            (English, BreakContinue) => "Continue Playing",
            (Chinese, TutorialWelcome) => "欢迎! 将积木从右侧托盘拖拽到底盘上",
            (English, TutorialWelcome) => "Welcome! Drag blocks from the tray to the board",
            (Chinese, TutorialRotate) => "拖拽时按 R 旋转积木，按 F 翻转积木",
            (English, TutorialRotate) => "Press R to rotate and F to flip while dragging",
            (Chinese, TutorialRemove) => "右键点击底盘上的积木可以将其移除",
            (English, TutorialRemove) => "Right-click a placed block to remove it",
            #[cfg(target_os = "macos")]
            (Chinese, TutorialHint) => "卡住了? 点击提示按钮获取帮助 (Cmd+Z 撤销)",
            #[cfg(not(target_os = "macos"))]
            (Chinese, TutorialHint) => "卡住了? 点击提示按钮获取帮助 (Ctrl+Z 撤销)",
            #[cfg(target_os = "macos")]
            (English, TutorialHint) => "Stuck? Click Hint for help (Cmd+Z to undo)",
            #[cfg(not(target_os = "macos"))]
            (English, TutorialHint) => "Stuck? Click Hint for help (Ctrl+Z to undo)",
            (Chinese, TutorialReady) => "准备好了! 选择一个模式开始游戏吧",
            (English, TutorialReady) => "You're ready! Choose a mode to start playing",
            (Chinese, TutorialNext) => "下一步",
            (English, TutorialNext) => "Next",
            (Chinese, TutorialSkip) => "跳过教程",
            (English, TutorialSkip) => "Skip Tutorial",
            (Chinese, SaveCorrupted) => "上次的存档已损坏，已备份",
            (English, SaveCorrupted) => "Previous save was corrupted; a backup was created.",
            (Chinese, SaveVersionUnsupported) => "存档版本过新，无法加载，已备份",
            (English, SaveVersionUnsupported) => "Save file version too new to load; a backup was created.",
            (Chinese, Solving) => "求解中",
            (English, Solving) => "Solving",
            (Chinese, Cancel) => "取消",
            (English, Cancel) => "Cancel",
            (Chinese, SolveCancelled) => "已取消",
            (English, SolveCancelled) => "Cancelled",
            (Chinese, DeadEndSprout) => "这里好像走不通啦，撤回上一步试试？",
            (English, DeadEndSprout) => "This doesn't seem to fit — try undoing your last move?",
            (Chinese, DeadEndArtisan) => "当前局面无解，建议撤销",
            (English, DeadEndArtisan) => "No solution from here — consider undoing.",
            (Chinese, DeadEndMaster) => "无解",
            (English, DeadEndMaster) => "No solution.",
            (Chinese, NudgeSprout) => "需要帮忙吗？",
            (English, NudgeSprout) => "Need a hand?",
            (Chinese, NudgeArtisan) => "卡住了？轻点查看提示",
            (English, NudgeArtisan) => "Stuck? Tap hint for a nudge.",
            (Chinese, HintL1) => "这里很紧，能盖住它的放法最少",
            (English, HintL1) => "This spot is tight — fewest ways to cover it.",
            (Chinese, HintL2) => "这块积木的放法很少了，先处理它",
            (English, HintL2) => "This block has few spots left — try it first.",
            (Chinese, HintDisabled) => "该档位下不可用",
            (English, HintDisabled) => "Not available at this tier.",
            (Chinese, HintDowngraded) => "木币不足，已降为更低提示",
            (English, HintDowngraded) => "Not enough coins — downgraded to a lower hint.",
            (Chinese, NudgeDismiss) => "我自己试试",
            (English, NudgeDismiss) => "I'll try myself",
            (Chinese, SelectGame) => "选择游戏",
            (English, SelectGame) => "Select a Game",
            (Chinese, Levels) => "关",
            (English, Levels) => "levels",
            (Chinese, BackToHome) => "返回合集",
            (English, BackToHome) => "Back to Collection",
            (Chinese, Settings) => "设置",
            (English, Settings) => "Settings",
            (Chinese, Rotate) => "旋转",
            (English, Rotate) => "Rotate",
            (Chinese, Flip) => "翻转",
            (English, Flip) => "Flip",
            (Chinese, BackToModes) => "返回",
            (English, BackToModes) => "Back",
            (Chinese, NextStage) => "下一关",
            (English, NextStage) => "Next Stage",
            (Chinese, ThemeSunlit) => "日间原木",
            (English, ThemeSunlit) => "Sunlit",
            (Chinese, ThemeWalnut) => "夜间胡桃",
            (English, ThemeWalnut) => "Walnut",
            (Chinese, NewStamp) => "获得新工坊印章!",
            (English, NewStamp) => "New Workshop Stamp!",
            (Chinese, StampImproved) => "星级刷新!",
            (English, StampImproved) => "New Best Stars!",
            (Chinese, MaterialUnlocked) => "解锁新桌面材质",
            (English, MaterialUnlocked) => "Unlocked Material",
            (Chinese, DailyChallenge) => "每日木榫",
            (English, DailyChallenge) => "Daily Puzzle",
            (Chinese, DailySubtitle) => "每日一局，不计连胜，随时轻松开玩",
            (English, DailySubtitle) => "One fresh board each day, no streaks",
            (Chinese, DailyComplete) => "今日木榫已完成!",
            (English, DailyComplete) => "Daily Puzzle Complete!",
            (Chinese, Stages) => "工坊关卡",
            (English, Stages) => "Workshop Stages",
            (Chinese, StageProgress) => "关卡进度",
            (English, StageProgress) => "Stage Progress",
            (Chinese, Obstacles) => "木钉",
            (English, Obstacles) => "Pegs",
            (Chinese, ChapterBasics) => "工坊入门",
            (English, ChapterBasics) => "Workshop Basics",
            (Chinese, ChapterChamfered) => "异形木框",
            (English, ChapterChamfered) => "Chamfered Frames",
            (Chinese, ChapterPegged) => "木钉阵局",
            (English, ChapterPegged) => "Pegged Boards",
            (Chinese, ChapterMaster) => "匠师剪影",
            (English, ChapterMaster) => "Master Silhouettes",
            (Chinese, CategoryAll) => "全部",
            (English, CategoryAll) => "All",
            (Chinese, CategoryNature) => "自然",
            (English, CategoryNature) => "Nature",
            (Chinese, CategoryAnimals) => "动物",
            (English, CategoryAnimals) => "Animals",
            (Chinese, CategoryArchitecture) => "建筑",
            (English, CategoryArchitecture) => "Architecture",
            (Chinese, CategoryVehicles) => "载具",
            (English, CategoryVehicles) => "Vehicles",
            (Chinese, CategoryWorkshop) => "工坊",
            (English, CategoryWorkshop) => "Workshop",
        }
    }

    pub fn level_name(lang: &Language, level: &LadderLevel) -> &'static str {
        match (lang, level) {
            (Language::Chinese, LadderLevel::Level1) => "第1关 (6x4)",
            (Language::English, LadderLevel::Level1) => "Lv1 (6x4)",
            (Language::Chinese, LadderLevel::Level2) => "第2关 (6x6)",
            (Language::English, LadderLevel::Level2) => "Lv2 (6x6)",
            (Language::Chinese, LadderLevel::Level3) => "第3关 (6x9)",
            (Language::English, LadderLevel::Level3) => "Lv3 (6x9)",
            (Language::Chinese, LadderLevel::Level4) => "第4关 (6x10)",
            (Language::English, LadderLevel::Level4) => "Lv4 (6x10)",
            (Language::Chinese, LadderLevel::Level5) => "第5关 (6x11)",
            (Language::English, LadderLevel::Level5) => "Lv5 (6x11)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v03_i18n_keys_are_bilingual_and_zero_tofu() {
        let keys = [
            I18nKey::Rotate,
            I18nKey::Flip,
            I18nKey::BackToModes,
            I18nKey::NextStage,
            I18nKey::ThemeSunlit,
            I18nKey::ThemeWalnut,
            I18nKey::NewStamp,
            I18nKey::StampImproved,
            I18nKey::MaterialUnlocked,
            I18nKey::DailyChallenge,
            I18nKey::DailySubtitle,
            I18nKey::DailyComplete,
            I18nKey::Stages,
            I18nKey::StageProgress,
            I18nKey::Obstacles,
            I18nKey::ChapterBasics,
            I18nKey::ChapterChamfered,
            I18nKey::ChapterPegged,
            I18nKey::ChapterMaster,
            I18nKey::CategoryAll,
            I18nKey::CategoryNature,
            I18nKey::CategoryAnimals,
            I18nKey::CategoryArchitecture,
            I18nKey::CategoryVehicles,
            I18nKey::CategoryWorkshop,
        ];
        for key in keys {
            for lang in [Language::Chinese, Language::English] {
                let s = I18n::t(&lang, key);
                assert!(!s.is_empty(), "{key:?} ({lang:?}) must not be empty");
                for ch in s.chars() {
                    assert!(
                        (ch as u32) < 0x1F000,
                        "{key:?} ({lang:?}) contains emoji U+{:04X}",
                        ch as u32
                    );
                    let crisp = ch.is_ascii()
                        || matches!(
                            ch as u32,
                            0x3000..=0x303F | 0x4E00..=0x9FFF | 0xFF00..=0xFFEF
                        );
                    assert!(
                        crisp,
                        "{key:?} ({lang:?}) contains non-crisp glyph U+{:04X} ({ch})",
                        ch as u32
                    );
                }
            }
        }
    }
}
