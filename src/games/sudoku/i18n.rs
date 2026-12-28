// Wood Sudoku i18n: type-safe bilingual keys (zh-CN / English) with strictly
// zero emoji or tofu-prone Unicode symbols.

use crate::core::Language;

use super::board::SudokuSize;

/// Localized string keys for Wood Sudoku.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum I18nKey {
    Title,
    SelectLevel,
    Size4x4,
    Size6x6,
    Size9x9,
    Notes,
    NotesOn,
    NotesOff,
    Erase,
    Hint,
    SolveStep,
    Undo,
    Redo,
    Reset,
    Back,
    BackToLevels,
    NextLevel,
    Moves,
    Time,
    Filled,
    ConflictWarn,
    HintL1,
    HintL2,
    HintL3,
    HintDeadEnd,
    Won,
    WonSub,
    NewStamp,
    Controls,
}

/// Bilingual translator for Wood Sudoku UI labels.
pub struct I18n;

impl I18n {
    /// Translate `key` into the requested `lang`.
    pub fn t(lang: &Language, key: I18nKey) -> &'static str {
        use I18nKey::*;
        use Language::*;
        match (lang, key) {
            (Chinese, Title) => "木刻数独",
            (English, Title) => "Wood Sudoku",
            (Chinese, SelectLevel) => "选择关卡",
            (English, SelectLevel) => "Select Level",
            (Chinese, Size4x4) => "4×4 启蒙",
            (English, Size4x4) => "4×4 Starter",
            (Chinese, Size6x6) => "6×6 进阶",
            (English, Size6x6) => "6×6 Artisan",
            (Chinese, Size9x9) => "9×9 经典",
            (English, Size9x9) => "9×9 Classic",
            (Chinese, Notes) => "草稿",
            (English, Notes) => "Notes",
            (Chinese, NotesOn) => "草稿: 开",
            (English, NotesOn) => "Notes: ON",
            (Chinese, NotesOff) => "草稿: 关",
            (English, NotesOff) => "Notes: OFF",
            (Chinese, Erase) => "擦除",
            (English, Erase) => "Erase",
            (Chinese, Hint) => "提示",
            (English, Hint) => "Hint",
            (Chinese, SolveStep) => "单步解法",
            (English, SolveStep) => "Solve Step",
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
            (Chinese, Reset) => "重置 (Shift+R)",
            (English, Reset) => "Reset (Shift+R)",
            (Chinese, Back) => "返回",
            (English, Back) => "Back",
            (Chinese, BackToLevels) => "选关",
            (English, BackToLevels) => "Levels",
            (Chinese, NextLevel) => "下一关",
            (English, NextLevel) => "Next Level",
            (Chinese, Moves) => "步数",
            (English, Moves) => "Moves",
            (Chinese, Time) => "用时",
            (English, Time) => "Time",
            (Chinese, Filled) => "已填",
            (English, Filled) => "Filled",
            (Chinese, ConflictWarn) => "冲突提示: 同行、同列或同宫存在重复数字",
            (English, ConflictWarn) => "Duplicate number in row, column, or box",
            (Chinese, HintL1) => "提示 (L1): 优先关注高亮格",
            (English, HintL1) => "Hint (L1): Focus on the highlighted cell",
            (Chinese, HintL2) => "提示 (L2): 高亮格候选数字",
            (English, HintL2) => "Hint (L2): Candidate digits for highlighted cell",
            (Chinese, HintL3) => "提示 (L3): 高亮格确定数字",
            (English, HintL3) => "Hint (L3): Exact digit for highlighted cell",
            (Chinese, HintDeadEnd) => "当前数字存在冲突或无解，请擦除或撤销",
            (English, HintDeadEnd) => "Current board has a conflict or no solution — undo or erase",
            (Chinese, Won) => "木刻数独完成!",
            (English, Won) => "Wood Sudoku Complete!",
            (Chinese, WonSub) => "行列与宫格数字全部契合",
            (English, WonSub) => "Every row, column, and box fits in harmony",
            (Chinese, NewStamp) => "获得新工坊印章!",
            (English, NewStamp) => "New Workshop Stamp!",
            #[cfg(target_os = "macos")]
            (Chinese, Controls) => "点击/方向键选格  数字键填入  N: 草稿  0/退格: 擦除  Cmd+Z: 撤销  Shift+R: 重置",
            #[cfg(not(target_os = "macos"))]
            (Chinese, Controls) => "点击/方向键选格  数字键填入  N: 草稿  0/退格: 擦除  Ctrl+Z: 撤销  Shift+R: 重置",
            #[cfg(target_os = "macos")]
            (English, Controls) => {
                "Click/Arrows: Select  1-9: Digit  N: Notes  0/Bksp: Erase  Cmd+Z: Undo  Shift+R: Reset"
            }
            #[cfg(not(target_os = "macos"))]
            (English, Controls) => {
                "Click/Arrows: Select  1-9: Digit  N: Notes  0/Bksp: Erase  Ctrl+Z: Undo  Shift+R: Reset"
            }
        }
    }

    /// Return the localized label for a `SudokuSize` variant.
    pub fn size_label(lang: &Language, size: SudokuSize) -> &'static str {
        match size {
            SudokuSize::Mini4x4 => Self::t(lang, I18nKey::Size4x4),
            SudokuSize::Mid6x6 => Self::t(lang, I18nKey::Size6x6),
            SudokuSize::Classic9x9 => Self::t(lang, I18nKey::Size9x9),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_safe_crisp_char(ch: char) -> bool {
        if ch.is_ascii() {
            return true;
        }
        if matches!(ch, '\u{00B7}' | '\u{00D7}' | '\u{2014}' | '\u{2605}') {
            return true;
        }
        let cp = ch as u32;
        // CJK Unified Ideographs + CJK Symbols/Punctuation + Fullwidth Forms.
        (0x3000..=0x303F).contains(&cp) || (0x4E00..=0x9FFF).contains(&cp) || (0xFF00..=0xFFEF).contains(&cp)
    }

    #[test]
    fn every_key_is_non_empty_and_zero_tofu() {
        let keys = [
            I18nKey::Title,
            I18nKey::SelectLevel,
            I18nKey::Size4x4,
            I18nKey::Size6x6,
            I18nKey::Size9x9,
            I18nKey::Notes,
            I18nKey::NotesOn,
            I18nKey::NotesOff,
            I18nKey::Erase,
            I18nKey::Hint,
            I18nKey::SolveStep,
            I18nKey::Undo,
            I18nKey::Redo,
            I18nKey::Reset,
            I18nKey::Back,
            I18nKey::BackToLevels,
            I18nKey::NextLevel,
            I18nKey::Moves,
            I18nKey::Time,
            I18nKey::Filled,
            I18nKey::ConflictWarn,
            I18nKey::HintL1,
            I18nKey::HintL2,
            I18nKey::HintL3,
            I18nKey::HintDeadEnd,
            I18nKey::Won,
            I18nKey::WonSub,
            I18nKey::NewStamp,
            I18nKey::Controls,
        ];

        for key in keys {
            for lang in [Language::Chinese, Language::English] {
                let s = I18n::t(&lang, key);
                assert!(!s.is_empty(), "{key:?} ({lang:?}) must not be empty");
                for ch in s.chars() {
                    assert!(
                        is_safe_crisp_char(ch),
                        "{key:?} ({lang:?}) contains disallowed glyph '{ch}' (U+{:04X})",
                        ch as u32
                    );
                }
            }
        }

        for size in SudokuSize::all() {
            for lang in [Language::Chinese, Language::English] {
                assert!(!I18n::size_label(&lang, size).is_empty());
            }
        }
    }
}
