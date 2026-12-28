// Sokoban i18n: type-safe bilingual keys (zh-CN / English).

use crate::core::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum I18nKey {
    Title,
    SelectLevel,
    Reset,
    Undo,
    Redo,
    Steps,
    Par,
    Best,
    Won,
    DeadlockWarn,
    Controls,
    Back,
    LevelLabel,
    Intro,
    Beginner,
    Intermediate,
    Advanced,
    CustomPacks,
    LoadPack,
    BonusPack,
    PackEmpty,
    PackError,
    BuiltInLevels,
    PackLevels,
    RefreshPacks,
    PackLoaded,
    Hint,
    SolveStep,
    HintL1,
    HintL2,
    HintL3,
    HintDeadEnd,
    DirUp,
    DirDown,
    DirLeft,
    DirRight,
    NextLevel,
    BackToLevels,
    ParMasterStamp,
    NewStamp,
}

pub struct I18n;

impl I18n {
    pub fn t(lang: &Language, key: I18nKey) -> &'static str {
        use I18nKey::*;
        use Language::*;
        match (lang, key) {
            (Chinese, Title) => "推箱仓库",
            (English, Title) => "Sokoban",
            (Chinese, SelectLevel) => "选择关卡",
            (English, SelectLevel) => "Select Level",
            (Chinese, Reset) => "重置 (Shift+R)",
            (English, Reset) => "Reset (Shift+R)",
            #[cfg(target_os = "macos")]
            (Chinese, Undo) => "撤销 (Cmd+Z)",
            #[cfg(not(target_os = "macos"))]
            (Chinese, Undo) => "撤销 (Ctrl+Z)",
            #[cfg(target_os = "macos")]
            (English, Undo) => "Undo (Cmd+Z)",
            #[cfg(not(target_os = "macos"))]
            (English, Undo) => "Undo (Ctrl+Z)",
            #[cfg(target_os = "macos")]
            (Chinese, Redo) => "重做 (Cmd+Shift+Z)",
            #[cfg(not(target_os = "macos"))]
            (Chinese, Redo) => "重做 (Ctrl+Shift+Z)",
            #[cfg(target_os = "macos")]
            (English, Redo) => "Redo (Cmd+Shift+Z)",
            #[cfg(not(target_os = "macos"))]
            (English, Redo) => "Redo (Ctrl+Shift+Z)",
            (Chinese, Steps) => "步数",
            (English, Steps) => "Steps",
            (Chinese, Par) => "目标",
            (English, Par) => "Par",
            (Chinese, Best) => "最佳",
            (English, Best) => "Best",
            (Chinese, Won) => "恭喜过关!",
            (English, Won) => "Level Complete!",
            (Chinese, DeadlockWarn) => "箱子卡死,建议撤销重来",
            (English, DeadlockWarn) => "Box is stuck — try undoing",
            #[cfg(target_os = "macos")]
            (Chinese, Controls) => "方向键/WASD/点击: 移动  Z/Cmd+Z: 撤销  Cmd+Shift+Z: 重做  Shift+R: 重置",
            #[cfg(not(target_os = "macos"))]
            (Chinese, Controls) => "方向键/WASD/点击: 移动  Z/Ctrl+Z: 撤销  Ctrl+Shift+Z: 重做  Shift+R: 重置",
            #[cfg(target_os = "macos")]
            (English, Controls) => "Arrows/WASD/Click: Move  Z/Cmd+Z: Undo  Cmd+Shift+Z: Redo  Shift+R: Reset",
            #[cfg(not(target_os = "macos"))]
            (English, Controls) => "Arrows/WASD/Click: Move  Z/Ctrl+Z: Undo  Ctrl+Shift+Z: Redo  Shift+R: Reset",
            (Chinese, Back) => "返回",
            (English, Back) => "Back",
            (Chinese, LevelLabel) => "第",
            (English, LevelLabel) => "Lv",
            (Chinese, Intro) => "入门",
            (English, Intro) => "Intro",
            (Chinese, Beginner) => "初级",
            (English, Beginner) => "Beginner",
            (Chinese, Intermediate) => "中级",
            (English, Intermediate) => "Intermediate",
            (Chinese, Advanced) => "高级",
            (English, Advanced) => "Advanced",
            (Chinese, CustomPacks) => "外部关卡包",
            (English, CustomPacks) => "Custom Packs",
            (Chinese, LoadPack) => "导入关卡包",
            (English, LoadPack) => "Load Pack",
            (Chinese, BonusPack) => "工坊附赠包",
            (English, BonusPack) => "Workshop Bonus Pack",
            (Chinese, PackEmpty) => "关卡包内没有可用关卡",
            (English, PackEmpty) => "No playable levels in pack",
            (Chinese, PackError) => "关卡包加载失败",
            (English, PackError) => "Failed to load level pack",
            (Chinese, BuiltInLevels) => "内置章节",
            (English, BuiltInLevels) => "Built-in Chapters",
            (Chinese, PackLevels) => "关卡包关卡",
            (English, PackLevels) => "Pack Levels",
            (Chinese, RefreshPacks) => "刷新关卡包",
            (English, RefreshPacks) => "Refresh Packs",
            (Chinese, PackLoaded) => "已加载关卡包",
            (English, PackLoaded) => "Pack Loaded",
            (Chinese, Hint) => "提示",
            (English, Hint) => "Hint",
            (Chinese, SolveStep) => "单步解法",
            (English, SolveStep) => "Solve Step",
            (Chinese, HintL1) => "提示 (L1): 关注高亮的箱子",
            (English, HintL1) => "Hint (L1): Focus on the highlighted box",
            (Chinese, HintL2) => "提示 (L2): 推动高亮箱子",
            (English, HintL2) => "Hint (L2): Push highlighted box",
            (Chinese, HintL3) => "提示 (L3): 下一步移动",
            (English, HintL3) => "Hint (L3): Next move",
            (Chinese, HintDeadEnd) => "当前局面无解，请撤销或重置",
            (English, HintDeadEnd) => "No solution from here — try undoing or resetting",
            (Chinese, DirUp) => "上",
            (English, DirUp) => "Up",
            (Chinese, DirDown) => "下",
            (English, DirDown) => "Down",
            (Chinese, DirLeft) => "左",
            (English, DirLeft) => "Left",
            (Chinese, DirRight) => "右",
            (English, DirRight) => "Right",
            (Chinese, NextLevel) => "下一关",
            (English, NextLevel) => "Next Level",
            (Chinese, BackToLevels) => "选关",
            (English, BackToLevels) => "Levels",
            (Chinese, ParMasterStamp) => "最优步数印章",
            (English, ParMasterStamp) => "Par Efficiency Stamp",
            (Chinese, NewStamp) => "获得新工坊印章!",
            (English, NewStamp) => "New Workshop Stamp!",
        }
    }

    /// Return the localized label for a movement direction.
    pub fn direction(lang: &Language, dir: super::level::Direction) -> &'static str {
        use super::level::Direction;
        match dir {
            Direction::Up => Self::t(lang, I18nKey::DirUp),
            Direction::Down => Self::t(lang, I18nKey::DirDown),
            Direction::Left => Self::t(lang, I18nKey::DirLeft),
            Direction::Right => Self::t(lang, I18nKey::DirRight),
        }
    }

    /// Return the localized chapter label for a `Difficulty`.
    pub fn difficulty(lang: &Language, diff: super::level::Difficulty) -> &'static str {
        use super::level::Difficulty;
        match diff {
            Difficulty::Intro => Self::t(lang, I18nKey::Intro),
            Difficulty::Beginner => Self::t(lang, I18nKey::Beginner),
            Difficulty::Intermediate => Self::t(lang, I18nKey::Intermediate),
            Difficulty::Advanced => Self::t(lang, I18nKey::Advanced),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_both_languages() {
        let keys = [
            I18nKey::Title,
            I18nKey::SelectLevel,
            I18nKey::Reset,
            I18nKey::Undo,
            I18nKey::Redo,
            I18nKey::Steps,
            I18nKey::Par,
            I18nKey::Best,
            I18nKey::Won,
            I18nKey::DeadlockWarn,
            I18nKey::Controls,
            I18nKey::Back,
            I18nKey::LevelLabel,
            I18nKey::Intro,
            I18nKey::Beginner,
            I18nKey::Intermediate,
            I18nKey::Advanced,
            I18nKey::CustomPacks,
            I18nKey::LoadPack,
            I18nKey::BonusPack,
            I18nKey::PackEmpty,
            I18nKey::PackError,
            I18nKey::BuiltInLevels,
            I18nKey::PackLevels,
            I18nKey::RefreshPacks,
            I18nKey::PackLoaded,
            I18nKey::Hint,
            I18nKey::SolveStep,
            I18nKey::HintL1,
            I18nKey::HintL2,
            I18nKey::HintL3,
            I18nKey::HintDeadEnd,
            I18nKey::DirUp,
            I18nKey::DirDown,
            I18nKey::DirLeft,
            I18nKey::DirRight,
            I18nKey::NextLevel,
            I18nKey::BackToLevels,
            I18nKey::ParMasterStamp,
            I18nKey::NewStamp,
        ];
        for k in keys {
            for lang in [Language::Chinese, Language::English] {
                let s = I18n::t(&lang, k);
                assert!(!s.is_empty());
                for ch in s.chars() {
                    let cp = ch as u32;
                    assert!(
                        cp < 0x1F000 && !(0x2600..=0x27BF).contains(&cp),
                        "{k:?} ({lang:?}) contains tofu-prone symbol/emoji U+{cp:04X}"
                    );
                }
            }
        }

        // Verify Difficulty helper maps all four chapters cleanly.
        for diff in super::super::level::Difficulty::all() {
            for lang in [Language::Chinese, Language::English] {
                assert!(!I18n::difficulty(&lang, diff).is_empty());
            }
        }
    }

    #[test]
    fn undo_label_matches_platform_command_modifier() {
        #[cfg(target_os = "macos")]
        let expected = "Cmd+Z";
        #[cfg(not(target_os = "macos"))]
        let expected = "Ctrl+Z";

        assert!(I18n::t(&Language::Chinese, I18nKey::Undo).contains(expected));
        assert!(I18n::t(&Language::English, I18nKey::Undo).contains(expected));
    }
}
