// Curated 18-level Wood Sudoku library across 4×4, 6×6, and 9×9 grids.
//
// All 18 puzzles are stored as compact validated digit strings and parsed once
// into a `OnceLock` cache so `library()` initializes in well under 1 ms. Unit
// tests verify dimensions, solution parity, zero conflicts, strict unique
// solvability (`count_solutions_capped(..., 2).0 == 1`), progressive clue
// counts, zero tofu glyphs, and `< 50 ms` total solve latency across all 18.

use std::sync::OnceLock;

use crate::core::Language;

use super::board::SudokuSize;

/// Total number of shipped built-in Wood Sudoku levels (6 per grid size).
pub const LIBRARY_COUNT: usize = 18;

/// Immutable metadata and grid definition for one Wood Sudoku level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SudokuLevel {
    pub key: String,
    pub name_zh: String,
    pub name_en: String,
    pub size: SudokuSize,
    pub clues: Vec<u8>,
    pub solution: Vec<u8>,
}

impl SudokuLevel {
    /// Localized display name for the active UI language.
    pub fn localized_name(&self, lang: &Language) -> &str {
        match lang {
            Language::Chinese => &self.name_zh,
            Language::English => &self.name_en,
        }
    }

    /// Number of initial given clues in this puzzle.
    pub fn clue_count(&self) -> usize {
        self.clues.iter().filter(|&&v| v != 0).count()
    }
}

struct LevelSpec {
    key: &'static str,
    name_zh: &'static str,
    name_en: &'static str,
    size: SudokuSize,
    clues: &'static str,
    solution: &'static str,
}

const LEVEL_SPECS: [LevelSpec; LIBRARY_COUNT] = [
    // --- 4×4 Starter (6 levels: progressive 10 -> 6 clues) ---
    LevelSpec {
        key: "sudoku_4x4_1",
        name_zh: "启蒙 · 四方初刻",
        name_en: "Starter 1 · First Four",
        size: SudokuSize::Mini4x4,
        clues: "0400010343201234",
        solution: "3412214343211234",
    },
    LevelSpec {
        key: "sudoku_4x4_2",
        name_zh: "启蒙 · 桦木对角",
        name_en: "Starter 2 · Birch Diagonal",
        size: SudokuSize::Mini4x4,
        clues: "0400130232104003",
        solution: "2431134232144123",
    },
    LevelSpec {
        key: "sudoku_4x4_3",
        name_zh: "启蒙 · 榫卯映照",
        name_en: "Starter 3 · Joinery Mirror",
        size: SudokuSize::Mini4x4,
        clues: "0012100000430421",
        solution: "4312123421433421",
    },
    LevelSpec {
        key: "sudoku_4x4_4",
        name_zh: "启蒙 · 错位木块",
        name_en: "Starter 4 · Offset Grain",
        size: SudokuSize::Mini4x4,
        clues: "0120230000411000",
        solution: "4123231432411432",
    },
    LevelSpec {
        key: "sudoku_4x4_5",
        name_zh: "启蒙 · 留白小局",
        name_en: "Starter 5 · Quiet Hollow",
        size: SudokuSize::Mini4x4,
        clues: "0302021004012000",
        solution: "1342421334212134",
    },
    LevelSpec {
        key: "sudoku_4x4_6",
        name_zh: "启蒙 · 四宫收官",
        name_en: "Starter 6 · Four-Box Finale",
        size: SudokuSize::Mini4x4,
        clues: "3200100000004301",
        solution: "3214143221434321",
    },
    // --- 6×6 Artisan (6 levels: progressive 20 -> 14 clues) ---
    LevelSpec {
        key: "sudoku_6x6_1",
        name_zh: "进阶 · 六格初章",
        name_en: "Artisan 1 · Six-Tile Dawn",
        size: SudokuSize::Mid6x6,
        clues: "010036020001564120000500156300342605",
        solution: "415236623451564123231564156342342615",
    },
    LevelSpec {
        key: "sudoku_6x6_2",
        name_zh: "进阶 · 双排木纹",
        name_en: "Artisan 2 · Twin Planks",
        size: SudokuSize::Mid6x6,
        clues: "100000426150601230030040304060562010",
        solution: "153426426153641235235641314562562314",
    },
    LevelSpec {
        key: "sudoku_6x6_3",
        name_zh: "进阶 · 交错嵌板",
        name_en: "Artisan 3 · Interlock Panel",
        size: SudokuSize::Mid6x6,
        clues: "532010100523620000040205450002000006",
        solution: "532614164523625341341265456132213456",
    },
    LevelSpec {
        key: "sudoku_6x6_4",
        name_zh: "进阶 · 匠心微雕",
        name_en: "Artisan 4 · Fine Chisel",
        size: SudokuSize::Mid6x6,
        clues: "060005501200000304000500006403432601",
        solution: "263145541236625314314562156423432651",
    },
    LevelSpec {
        key: "sudoku_6x6_5",
        name_zh: "进阶 · 静谧六宫",
        name_en: "Artisan 5 · Still Sixfold",
        size: SudokuSize::Mid6x6,
        clues: "040216102430600040000601230000005000",
        solution: "543216162435621543354621236154415362",
    },
    LevelSpec {
        key: "sudoku_6x6_6",
        name_zh: "进阶 · 胡桃巧解",
        name_en: "Artisan 6 · Walnut Riddle",
        size: SudokuSize::Mid6x6,
        clues: "004301530000000600100004006023200460",
        solution: "624351531246345612162534456123213465",
    },
    // --- 9×9 Classic (6 levels: progressive 42 -> 28 clues) ---
    LevelSpec {
        key: "sudoku_9x9_1",
        name_zh: "经典 · 九宫开篇",
        name_en: "Classic 1 · Ninefold Prelude",
        size: SudokuSize::Classic9x9,
        clues: "070480916104069520306010007428000730000097805709348000063074091010000070000100358",
        solution: "275483916184769523396512487428651739631297845759348162563874291812935674947126358",
    },
    LevelSpec {
        key: "sudoku_9x9_2",
        name_zh: "经典 · 晨光工坊",
        name_en: "Classic 2 · Sunlit Bench",
        size: SudokuSize::Classic9x9,
        clues: "000900604407020900008000070000203005009000201236518700670300100904651327312079000",
        solution: "523987614467125983198436572741293865859764231236518749675342198984651327312879456",
    },
    LevelSpec {
        key: "sudoku_9x9_3",
        name_zh: "经典 · 松木经纬",
        name_en: "Classic 3 · Cedar Loom",
        size: SudokuSize::Classic9x9,
        clues: "000800000073900052009200801000020005002107093931060204007090500100780340360050720",
        solution: "214835967873916452659274831746329185582147693931568274427693518195782346368451729",
    },
    LevelSpec {
        key: "sudoku_9x9_4",
        name_zh: "经典 · 严丝合缝",
        name_en: "Classic 4 · True Mortise",
        size: SudokuSize::Classic9x9,
        clues: "201000000065038109800000503020103680070000900058070042407300050600700004500080090",
        solution: "231597468765438129849621573924153687376842915158976342487369251692715834513284796",
    },
    LevelSpec {
        key: "sudoku_9x9_5",
        name_zh: "经典 · 沉木深思",
        name_en: "Classic 5 · Deep Walnut",
        size: SudokuSize::Classic9x9,
        clues: "050061082109000700000900103380000000000008090016030008000800000003052400594003807",
        solution: "457361982139285764628974153382496571745128396916537248271849635863752419594613827",
    },
    LevelSpec {
        key: "sudoku_9x9_6",
        name_zh: "经典 · 典藏九宫",
        name_en: "Classic 6 · Master Sanctuary",
        size: SudokuSize::Classic9x9,
        clues: "060017500000306070700900410009623100500000000000000924000500090350400007080000600",
        solution: "864217539195346872723985416479623158512894763638751924246578391351469287987132645",
    },
];

static LIBRARY_CACHE: OnceLock<Vec<SudokuLevel>> = OnceLock::new();

fn parse_digits(s: &str) -> Vec<u8> {
    s.bytes().map(|b| b.saturating_sub(b'0')).collect()
}

fn build_library() -> Vec<SudokuLevel> {
    LEVEL_SPECS
        .iter()
        .map(|spec| SudokuLevel {
            key: spec.key.to_string(),
            name_zh: spec.name_zh.to_string(),
            name_en: spec.name_en.to_string(),
            size: spec.size,
            clues: parse_digits(spec.clues),
            solution: parse_digits(spec.solution),
        })
        .collect()
}

/// Return all 18 curated Wood Sudoku levels (parsed once and cached in `OnceLock`).
pub fn library() -> Vec<SudokuLevel> {
    LIBRARY_CACHE.get_or_init(build_library).clone()
}

/// Return the 6 curated levels matching `size`.
pub fn levels_for_size(size: SudokuSize) -> Vec<SudokuLevel> {
    LIBRARY_CACHE
        .get_or_init(build_library)
        .iter()
        .filter(|lvl| lvl.size == size)
        .cloned()
        .collect()
}

/// Look up a built-in level by its unique key (e.g. `"sudoku_9x9_1"`).
pub fn find(key: &str) -> Option<SudokuLevel> {
    LIBRARY_CACHE
        .get_or_init(build_library)
        .iter()
        .find(|lvl| lvl.key == key)
        .cloned()
}

/// Total number of shipped built-in levels (`18`).
pub fn library_count() -> usize {
    LIBRARY_COUNT
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::time::Instant;

    use super::*;
    use crate::games::sudoku::board::SudokuGrid;
    use crate::games::sudoku::solver::{count_solutions_capped, solve};

    #[test]
    fn all_18_curated_levels_are_valid_unique_and_fast() {
        let init_start = Instant::now();
        let lib = library();
        let init_elapsed = init_start.elapsed();
        assert!(
            init_elapsed.as_millis() < 10,
            "library() must initialize in < 10ms, took {init_elapsed:?}"
        );

        assert_eq!(lib.len(), 18);
        assert_eq!(library_count(), 18);

        let mut seen_keys = HashSet::new();
        let mut seen_clues = HashSet::new();

        let solve_start = Instant::now();
        for lvl in &lib {
            let n = lvl.size.cell_count();
            assert!(seen_keys.insert(lvl.key.clone()), "duplicate key {}", lvl.key);
            assert!(
                seen_clues.insert(lvl.clues.clone()),
                "duplicate clue board for {}",
                lvl.key
            );
            assert_eq!(lvl.clues.len(), n, "{}: invalid clues len", lvl.key);
            assert_eq!(lvl.solution.len(), n, "{}: invalid solution len", lvl.key);
            assert!(
                !lvl.name_zh.is_empty() && !lvl.name_en.is_empty(),
                "{}: localized names must be non-empty",
                lvl.key
            );
            assert_eq!(lvl.localized_name(&Language::Chinese), lvl.name_zh);
            assert_eq!(lvl.localized_name(&Language::English), lvl.name_en);
            for ch in lvl.name_zh.chars().chain(lvl.name_en.chars()) {
                let cp = ch as u32;
                let ok = ch.is_ascii()
                    || matches!(ch, '\u{00B7}' | '\u{00D7}' | '\u{2014}')
                    || (0x3000..=0x303F).contains(&cp)
                    || (0x4E00..=0x9FFF).contains(&cp)
                    || (0xFF00..=0xFFEF).contains(&cp);
                assert!(ok, "{}: disallowed glyph '{ch}' (U+{cp:04X})", lvl.key);
            }

            // Zero initial conflicts and non-trivial (at least one empty cell).
            let clue_grid = SudokuGrid::from_cells(lvl.size, lvl.clues.clone()).expect("valid clues");
            assert!(
                clue_grid.conflicts().is_empty(),
                "{}: initial clues must have zero conflicts",
                lvl.key
            );
            assert!(
                clue_grid.empty_count() > 0,
                "{}: puzzle must have at least one empty cell",
                lvl.key
            );

            // Solution grid is valid and agrees with every given clue.
            let sol_grid = SudokuGrid::from_cells(lvl.size, lvl.solution.clone()).expect("valid solution");
            assert!(sol_grid.is_complete_and_valid(), "{}: solution must be valid", lvl.key);
            for (i, (&c, &s)) in lvl.clues.iter().zip(lvl.solution.iter()).enumerate() {
                if c != 0 {
                    assert_eq!(c, s, "{}: clue mismatch at idx {i}", lvl.key);
                }
            }

            // Strict unique solution proof (`cap = 2` returns exactly 1) + exact solution match.
            let (sol_count, _nodes) = count_solutions_capped(lvl.size, &lvl.clues, 2);
            assert_eq!(sol_count, 1, "{}: must have strictly 1 unique solution", lvl.key);
            assert_eq!(
                solve(lvl.size, &lvl.clues).as_deref(),
                Some(lvl.solution.as_slice()),
                "{}: solver output must match stored solution",
                lvl.key
            );
        }

        let total_solve = solve_start.elapsed();
        assert!(
            total_solve.as_millis() < 50,
            "verifying + solving all 18 levels must take < 50ms total, took {total_solve:?}"
        );
    }

    #[test]
    fn levels_for_size_and_find_queries_match_expected_layout() {
        for (size, prefix, expected_clues) in [
            (SudokuSize::Mini4x4, "sudoku_4x4_", [10, 9, 8, 7, 7, 6]),
            (SudokuSize::Mid6x6, "sudoku_6x6_", [20, 19, 17, 16, 15, 14]),
            (SudokuSize::Classic9x9, "sudoku_9x9_", [42, 39, 36, 33, 30, 28]),
        ] {
            let group = levels_for_size(size);
            assert_eq!(group.len(), 6);
            for (idx, lvl) in group.iter().enumerate() {
                let expected_key = format!("{prefix}{}", idx + 1);
                assert_eq!(lvl.key, expected_key);
                assert_eq!(lvl.clue_count(), expected_clues[idx]);
                assert_eq!(find(&expected_key), Some(lvl.clone()));
            }
        }
        assert!(find("sudoku_unknown").is_none());
    }
}
