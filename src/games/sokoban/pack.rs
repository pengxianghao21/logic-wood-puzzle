// External Sokoban level pack loader: supports multi-level XSB text packs
// (`.xsb` / `.txt`) and structured JSON packs (`.json`), plus the bundled
// Workshop Bonus pack (`assets/packs/workshop_bonus.xsb`).
//
// File and directory loaders NEVER hardcode user config paths — callers always
// pass explicit `&Path` arguments so tests stay 100% isolated in temp dirs.

use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::level::{parse_xsb, Difficulty, Level};
use super::state::SokobanState;

/// Embedded sample bonus pack shipped with the binary for one-click play.
const BUNDLED_BONUS_XSB: &str = include_str!("../../../assets/packs/workshop_bonus.xsb");

/// A loaded external (or bundled) Sokoban level pack.
#[derive(Clone, Debug)]
pub struct LevelPack {
    pub name: String,
    pub source_path: Option<PathBuf>,
    pub levels: Vec<Level>,
}

/// Descriptive error returned when parsing or loading a Sokoban level pack fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    Io { path: PathBuf, message: String },
    UnsupportedFormat { path: PathBuf },
    EmptyPack { pack_name: String },
    InvalidJson { message: String },
    InvalidLevel { index: usize, name: String, reason: String },
    InitialDeadlock { index: usize, name: String },
    UnsolvableLevel { index: usize, name: String },
    DuplicateKey { key: String },
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::Io { path, message } => {
                write!(f, "failed to read pack '{}': {}", path.display(), message)
            }
            PackError::UnsupportedFormat { path } => {
                write!(
                    f,
                    "unsupported level pack format '{}'; expected .xsb, .txt, or .json",
                    path.display()
                )
            }
            PackError::EmptyPack { pack_name } => {
                write!(f, "level pack '{pack_name}' contains no valid playable levels")
            }
            PackError::InvalidJson { message } => {
                write!(f, "invalid JSON level pack: {message}")
            }
            PackError::InvalidLevel { index, name, reason } => {
                write!(f, "level #{} ('{}') is invalid: {}", index + 1, name, reason)
            }
            PackError::InitialDeadlock { index, name } => {
                write!(
                    f,
                    "level #{} ('{}') starts in an unrecoverable freeze deadlock",
                    index + 1,
                    name
                )
            }
            PackError::UnsolvableLevel { index, name } => {
                write!(
                    f,
                    "level #{} ('{}') is unsolvable within the BFS solver budget",
                    index + 1,
                    name
                )
            }
            PackError::DuplicateKey { key } => {
                write!(f, "duplicate level key '{key}' in level pack")
            }
        }
    }
}

impl Error for PackError {}

/// Validation policy for invalid, deadlocked, or unsolvable levels in a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidationMode {
    /// Reject the entire pack on the first invalid, deadlocked, or unsolvable level.
    Strict,
    /// Skip invalid, deadlocked, or unsolvable levels cleanly; fail only if zero
    /// playable levels remain.
    SkipInvalid,
}

/// Parse a multi-level `.xsb` / `.txt` pack in strict mode (rejects malformed,
/// initially deadlocked, or unsolvable levels).
///
/// Levels may be separated by blank lines or `; Title` / `Title:` headers;
/// comment lines starting with `;` or `//` are ignored. Levels receive
/// deterministic keys `pack_<slug>_1..N`.
pub fn parse_xsb_pack(raw: &str, pack_name: &str) -> Result<LevelPack, PackError> {
    parse_xsb_pack_with_mode(raw, pack_name, ValidationMode::Strict)
}

/// Parse a multi-level `.xsb` / `.txt` pack with an explicit [`ValidationMode`].
pub fn parse_xsb_pack_with_mode(raw: &str, pack_name: &str, mode: ValidationMode) -> Result<LevelPack, PackError> {
    let display_name = normalize_pack_name(pack_name);
    let slug = slugify(&display_name);
    let raw_clean = raw.strip_prefix('\u{feff}').unwrap_or(raw);

    let blocks = split_xsb_blocks(raw_clean);
    if blocks.is_empty() {
        return Err(PackError::EmptyPack {
            pack_name: display_name,
        });
    }

    let mut levels = Vec::new();
    let mut seen_keys = HashSet::new();

    for (idx, block) in blocks.into_iter().enumerate() {
        let level_name = block.title.unwrap_or_else(|| format!("Level {}", idx + 1));
        let difficulty = match block.difficulty_raw {
            Some(ref d) => match parse_difficulty(d) {
                Some(parsed) => parsed,
                None => {
                    let err = PackError::InvalidLevel {
                        index: idx,
                        name: level_name,
                        reason: format!("unrecognized difficulty '{d}'"),
                    };
                    if mode == ValidationMode::SkipInvalid {
                        continue;
                    }
                    return Err(err);
                }
            },
            None => Difficulty::Beginner,
        };

        let next_num = levels.len() + 1;
        let key = format!("pack_{slug}_{next_num}");
        let xsb = block.lines.join("\n");

        match validate_and_build_level(idx, &key, &level_name, difficulty, &xsb) {
            Ok(level) => {
                if !seen_keys.insert(level.key.clone()) {
                    return Err(PackError::DuplicateKey { key: level.key });
                }
                levels.push(level);
            }
            Err(err) => {
                if mode == ValidationMode::SkipInvalid {
                    continue;
                }
                return Err(err);
            }
        }
    }

    if levels.is_empty() {
        return Err(PackError::EmptyPack {
            pack_name: display_name,
        });
    }

    Ok(LevelPack {
        name: display_name,
        source_path: None,
        levels,
    })
}

#[derive(Debug, Deserialize)]
struct JsonPackSchema {
    pack_name: String,
    levels: Vec<JsonLevelEntry>,
}

#[derive(Debug, Deserialize)]
struct JsonLevelEntry {
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    difficulty: Option<String>,
    xsb: JsonXsb,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum JsonXsb {
    Single(String),
    Lines(Vec<String>),
}

impl JsonXsb {
    fn into_string(self) -> String {
        match self {
            JsonXsb::Single(s) => s,
            JsonXsb::Lines(lines) => lines.join("\n"),
        }
    }
}

/// Parse a structured JSON level pack in strict mode.
///
/// Expected schema:
/// ```json
/// {
///   "pack_name": "My Pack",
///   "levels": [
///     { "key": "...", "name": "...", "difficulty": "intro|beginner|intermediate|advanced", "xsb": "..." }
///   ]
/// }
/// ```
/// `key`, `name`, and `difficulty` are optional with sensible deterministic defaults.
pub fn parse_json_pack(raw: &str) -> Result<LevelPack, PackError> {
    parse_json_pack_with_mode(raw, ValidationMode::Strict)
}

/// Parse a structured JSON level pack with an explicit [`ValidationMode`].
pub fn parse_json_pack_with_mode(raw: &str, mode: ValidationMode) -> Result<LevelPack, PackError> {
    let raw_clean = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let schema: JsonPackSchema =
        serde_json::from_str(raw_clean).map_err(|e| PackError::InvalidJson { message: e.to_string() })?;

    let display_name = schema.pack_name.trim().to_string();
    if display_name.is_empty() {
        return Err(PackError::InvalidJson {
            message: "pack_name must not be empty".to_string(),
        });
    }

    if schema.levels.is_empty() {
        return Err(PackError::EmptyPack {
            pack_name: display_name,
        });
    }

    let slug = slugify(&display_name);
    let mut levels = Vec::new();
    let mut seen_keys = HashSet::new();

    for (idx, entry) in schema.levels.into_iter().enumerate() {
        let level_name = entry
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("Level {}", idx + 1));

        let difficulty = match entry.difficulty.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(d) => match parse_difficulty(d) {
                Some(parsed) => parsed,
                None => {
                    let err = PackError::InvalidLevel {
                        index: idx,
                        name: level_name,
                        reason: format!("unrecognized difficulty '{d}'"),
                    };
                    if mode == ValidationMode::SkipInvalid {
                        continue;
                    }
                    return Err(err);
                }
            },
            None => Difficulty::Beginner,
        };

        let key = entry
            .key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("pack_{slug}_{}", levels.len() + 1));

        let xsb = entry.xsb.into_string();
        match validate_and_build_level(idx, &key, &level_name, difficulty, &xsb) {
            Ok(level) => {
                if !seen_keys.insert(level.key.clone()) {
                    let err = PackError::DuplicateKey { key: level.key };
                    if mode == ValidationMode::SkipInvalid {
                        continue;
                    }
                    return Err(err);
                }
                levels.push(level);
            }
            Err(err) => {
                if mode == ValidationMode::SkipInvalid {
                    continue;
                }
                return Err(err);
            }
        }
    }

    if levels.is_empty() {
        return Err(PackError::EmptyPack {
            pack_name: display_name,
        });
    }

    Ok(LevelPack {
        name: display_name,
        source_path: None,
        levels,
    })
}

/// Load a level pack from an explicit filesystem path, dispatching `.json` vs
/// `.xsb`/`.txt` by extension (case-insensitive).
pub fn load_pack_from_path(path: &Path) -> Result<LevelPack, PackError> {
    load_pack_from_path_with_mode(path, ValidationMode::Strict)
}

/// Load a level pack from an explicit filesystem path with an explicit [`ValidationMode`].
pub fn load_pack_from_path_with_mode(path: &Path, mode: ValidationMode) -> Result<LevelPack, PackError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    match ext.as_deref() {
        Some("json") => {
            let raw = read_pack_file(path)?;
            let mut pack = parse_json_pack_with_mode(&raw, mode)?;
            pack.source_path = Some(path.to_path_buf());
            Ok(pack)
        }
        Some("xsb") | Some("txt") => {
            let raw = read_pack_file(path)?;
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Custom Pack");
            let mut pack = parse_xsb_pack_with_mode(&raw, stem, mode)?;
            pack.source_path = Some(path.to_path_buf());
            Ok(pack)
        }
        _ => Err(PackError::UnsupportedFormat {
            path: path.to_path_buf(),
        }),
    }
}

/// Discover and load all `*.xsb`, `*.txt`, and `*.json` packs in `dir` in sorted
/// path order. Returns an empty `Vec` if `dir` does not exist or is not a directory.
pub fn discover_packs_in_dir(dir: &Path) -> Vec<Result<LevelPack, PackError>> {
    if !dir.exists() || !dir.is_dir() {
        return Vec::new();
    }

    let entries = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(err) => {
            return vec![Err(PackError::Io {
                path: dir.to_path_buf(),
                message: err.to_string(),
            })];
        }
    };

    let mut paths = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let is_pack_ext = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "xsb" | "txt" | "json"));
        if is_pack_ext {
            paths.push(p);
        }
    }

    paths.sort();
    paths.into_iter().map(|p| load_pack_from_path(&p)).collect()
}

/// Return the bundled Workshop Bonus pack embedded from `assets/packs/workshop_bonus.xsb`.
pub fn bundled_bonus_pack() -> LevelPack {
    parse_xsb_pack(BUNDLED_BONUS_XSB, "Workshop Bonus").expect("bundled workshop_bonus.xsb must be valid")
}

// --- Internal helpers ---

fn read_pack_file(path: &Path) -> Result<String, PackError> {
    fs::read_to_string(path).map_err(|err| PackError::Io {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}

struct RawXsbBlock {
    title: Option<String>,
    difficulty_raw: Option<String>,
    lines: Vec<String>,
}

fn split_xsb_blocks(raw: &str) -> Vec<RawXsbBlock> {
    let mut blocks = Vec::new();
    let mut board_lines: Vec<String> = Vec::new();
    let mut explicit_title: Option<String> = None;
    let mut comment_title: Option<String> = None;
    let mut pending_difficulty: Option<String> = None;

    let flush = |blocks: &mut Vec<RawXsbBlock>,
                 board_lines: &mut Vec<String>,
                 explicit_title: &mut Option<String>,
                 comment_title: &mut Option<String>,
                 pending_difficulty: &mut Option<String>| {
        if !board_lines.is_empty() {
            let title = explicit_title.take().or_else(|| comment_title.take());
            let difficulty_raw = pending_difficulty.take();
            blocks.push(RawXsbBlock {
                title,
                difficulty_raw,
                lines: std::mem::take(board_lines),
            });
            *explicit_title = None;
            *comment_title = None;
            *pending_difficulty = None;
        }
    };

    for line in raw.lines() {
        let trimmed = line.trim();

        // Blank line separates levels and clears stray file-level bare comments.
        if trimmed.is_empty() {
            if !board_lines.is_empty() {
                flush(
                    &mut blocks,
                    &mut board_lines,
                    &mut explicit_title,
                    &mut comment_title,
                    &mut pending_difficulty,
                );
            } else {
                comment_title = None;
            }
            continue;
        }

        // Pure `//` comment line: ignored (also separates if following a board).
        if trimmed.starts_with("//") {
            if !board_lines.is_empty() {
                flush(
                    &mut blocks,
                    &mut board_lines,
                    &mut explicit_title,
                    &mut comment_title,
                    &mut pending_difficulty,
                );
            }
            continue;
        }

        // `;` comment or header (`; Title: ...`, `; Difficulty: ...`, `; Name`).
        if let Some(after_semi) = trimmed.strip_prefix(';') {
            if !board_lines.is_empty() {
                flush(
                    &mut blocks,
                    &mut board_lines,
                    &mut explicit_title,
                    &mut comment_title,
                    &mut pending_difficulty,
                );
            }
            let inner = after_semi.trim();
            if inner.is_empty() {
                continue;
            }
            if let Some(rest) = strip_ascii_prefix_ci(inner, "title:") {
                let t = rest.trim();
                if !t.is_empty() {
                    explicit_title = Some(t.to_string());
                }
            } else if let Some(rest) = strip_ascii_prefix_ci(inner, "difficulty:") {
                let d = rest.trim();
                if !d.is_empty() {
                    pending_difficulty = Some(d.to_string());
                }
            } else if is_ignored_metadata_tag(inner) {
                // Ignore Author:/Comment:/Collection:/Description: lines.
            } else if comment_title.is_none() {
                comment_title = Some(inner.to_string());
            }
            continue;
        }

        // Bare `Title:` header (without leading `;`).
        if let Some(rest) = strip_ascii_prefix_ci(trimmed, "title:") {
            if !board_lines.is_empty() {
                flush(
                    &mut blocks,
                    &mut board_lines,
                    &mut explicit_title,
                    &mut comment_title,
                    &mut pending_difficulty,
                );
            }
            let t = rest.trim();
            if !t.is_empty() {
                explicit_title = Some(t.to_string());
            }
            continue;
        }

        // Bare `Difficulty:` header (without leading `;`).
        if let Some(rest) = strip_ascii_prefix_ci(trimmed, "difficulty:") {
            if !board_lines.is_empty() {
                flush(
                    &mut blocks,
                    &mut board_lines,
                    &mut explicit_title,
                    &mut comment_title,
                    &mut pending_difficulty,
                );
            }
            let d = rest.trim();
            if !d.is_empty() {
                pending_difficulty = Some(d.to_string());
            }
            continue;
        }

        // Board line: preserve leading whitespace so ragged XSB maps keep column alignment.
        board_lines.push(line.trim_end_matches('\r').to_string());
    }

    flush(
        &mut blocks,
        &mut board_lines,
        &mut explicit_title,
        &mut comment_title,
        &mut pending_difficulty,
    );

    blocks
}

fn validate_and_build_level(
    index: usize,
    key: &str,
    name: &str,
    difficulty: Difficulty,
    xsb: &str,
) -> Result<Level, PackError> {
    let mut player_count = 0usize;
    let mut box_count = 0usize;
    let mut goal_count = 0usize;
    let mut has_lines = false;

    for line in xsb.lines() {
        has_lines = true;
        for ch in line.chars() {
            match ch {
                '#' | ' ' | '-' => {}
                '.' | '_' => goal_count += 1,
                '$' => box_count += 1,
                '*' => {
                    box_count += 1;
                    goal_count += 1;
                }
                '@' => player_count += 1,
                '+' => {
                    player_count += 1;
                    goal_count += 1;
                }
                other => {
                    return Err(PackError::InvalidLevel {
                        index,
                        name: name.to_string(),
                        reason: format!("unexpected XSB character '{other}'"),
                    });
                }
            }
        }
    }

    if !has_lines {
        return Err(PackError::InvalidLevel {
            index,
            name: name.to_string(),
            reason: "empty board".to_string(),
        });
    }
    if player_count != 1 {
        return Err(PackError::InvalidLevel {
            index,
            name: name.to_string(),
            reason: format!("expected exactly 1 player, found {player_count}"),
        });
    }
    if box_count == 0 {
        return Err(PackError::InvalidLevel {
            index,
            name: name.to_string(),
            reason: "level must contain at least 1 box".to_string(),
        });
    }
    if box_count != goal_count {
        return Err(PackError::InvalidLevel {
            index,
            name: name.to_string(),
            reason: format!("mismatched boxes ({box_count}) and goals ({goal_count})"),
        });
    }

    let level = parse_xsb(key, name, difficulty, xsb).ok_or_else(|| PackError::InvalidLevel {
        index,
        name: name.to_string(),
        reason: "failed to parse XSB grid".to_string(),
    })?;

    let state = SokobanState::new(level.clone());
    if state.is_deadlocked() {
        return Err(PackError::InitialDeadlock {
            index,
            name: name.to_string(),
        });
    }

    if level.par().is_none() {
        return Err(PackError::UnsolvableLevel {
            index,
            name: name.to_string(),
        });
    }

    Ok(level)
}

fn parse_difficulty(raw: &str) -> Option<Difficulty> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "intro" => Some(Difficulty::Intro),
        "beginner" => Some(Difficulty::Beginner),
        "intermediate" => Some(Difficulty::Intermediate),
        "advanced" => Some(Difficulty::Advanced),
        _ => None,
    }
}

fn normalize_pack_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        "Custom Pack".to_string()
    } else {
        trimmed.to_string()
    }
}

fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !out.is_empty() && !prev_sep {
            out.push('_');
            prev_sep = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        let hash = fnv1a_32(name.as_bytes());
        format!("custom_{hash:08x}")
    } else {
        out
    }
}

fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn strip_ascii_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let sb = s.as_bytes();
    let pb = prefix.as_bytes();
    if sb.len() >= pb.len() && sb[..pb.len()].eq_ignore_ascii_case(pb) {
        Some(&s[pb.len()..])
    } else {
        None
    }
}

fn is_ignored_metadata_tag(s: &str) -> bool {
    strip_ascii_prefix_ci(s, "author:").is_some()
        || strip_ascii_prefix_ci(s, "comment:").is_some()
        || strip_ascii_prefix_ci(s, "collection:").is_some()
        || strip_ascii_prefix_ci(s, "description:").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{HintProvider, HintResult};
    use crate::games::sokoban::hint::SokobanHintProvider;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(tag: &str) -> Self {
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!("lwp_soko_pack_test_{tag}_{pid}_{seq}"));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn bundled_bonus_pack_loads_four_solvable_playable_levels() {
        let pack = bundled_bonus_pack();
        assert_eq!(pack.name, "Workshop Bonus");
        assert!(pack.source_path.is_none());
        assert_eq!(pack.levels.len(), 4);

        let expected_names = ["Cedar Entry", "Joiner's Pocket", "Timber Relay", "Artisan Vault"];
        let provider = SokobanHintProvider::new();

        for (i, lvl) in pack.levels.iter().enumerate() {
            assert_eq!(lvl.key, format!("pack_workshop_bonus_{}", i + 1));
            assert_eq!(lvl.name, expected_names[i]);
            assert!(lvl.par().is_some_and(|p| p > 0));

            let mut state = SokobanState::from_level(lvl.clone());
            assert!(!state.is_won());
            assert!(!state.is_deadlocked());

            let HintResult::Ok(solution) = provider.full_solution(&state) else {
                panic!("bundled bonus level {} must be solvable via hint provider", lvl.key);
            };
            for dir in solution {
                state.move_player(dir);
            }
            assert!(state.is_won(), "replaying solution must win {}", lvl.key);
        }
    }

    #[test]
    fn parse_xsb_pack_handles_headers_comments_blank_lines_and_ragged_rows() {
        let raw = "\u{feff}; Pack file header comment\n\
                   // Another top-level comment\n\
                   \n\
                   ; Title: First Push\n\
                   ; Difficulty: intro\n\
                   #####\n\
                   #.$ #\n\
                   # @ #\n\
                   #####\n\
                   \n\
                   // Separating comment\n\
                   Title: Ragged Alcove\n\
                     #####\n\
                   ###.  #\n\
                   #  $  #\n\
                   #  @###\n\
                   #####\n\
                   ; Direct Header Split\n\
                   #####\n\
                   #.  #\n\
                   # $ #\n\
                   # @ #\n\
                   #####\n";

        let pack = parse_xsb_pack(raw, "My Wood Pack!").expect("valid XSB pack");
        assert_eq!(pack.name, "My Wood Pack!");
        assert_eq!(pack.levels.len(), 3);
        assert_eq!(pack.levels[0].key, "pack_my_wood_pack_1");
        assert_eq!(pack.levels[0].name, "First Push");
        assert_eq!(pack.levels[0].difficulty, Difficulty::Intro);
        assert_eq!(pack.levels[0].par(), Some(4));

        assert_eq!(pack.levels[1].key, "pack_my_wood_pack_2");
        assert_eq!(pack.levels[1].name, "Ragged Alcove");
        assert_eq!(pack.levels[1].difficulty, Difficulty::Beginner);
        assert_eq!(pack.levels[1].width, 7);
        assert!(pack.levels[1].par().is_some());

        assert_eq!(pack.levels[2].key, "pack_my_wood_pack_3");
        assert_eq!(pack.levels[2].name, "Direct Header Split");
        assert!(pack.levels[2].par().is_some());
    }

    #[test]
    fn parse_xsb_pack_rejects_empty_malformed_deadlocked_and_unsolvable() {
        // Empty / comments only.
        assert!(matches!(
            parse_xsb_pack("; just a comment\n// another\n\n", "Empty"),
            Err(PackError::EmptyPack { .. })
        ));

        // Unknown character.
        let bad_char = "#####\n#.X #\n# @ #\n#####";
        assert!(matches!(
            parse_xsb_pack(bad_char, "BadChar"),
            Err(PackError::InvalidLevel { .. })
        ));

        // Box/goal count mismatch.
        let mismatch = "#####\n#.$$#\n# @ #\n#####";
        assert!(matches!(
            parse_xsb_pack(mismatch, "Mismatch"),
            Err(PackError::InvalidLevel { .. })
        ));

        // Duplicate player.
        let two_players = "#####\n#.$@#\n# @ #\n#####";
        assert!(matches!(
            parse_xsb_pack(two_players, "TwoPlayers"),
            Err(PackError::InvalidLevel { .. })
        ));

        // Initial freeze deadlock (box in non-goal corner).
        let deadlocked = "#####\n#$  #\n#   #\n#@ .#\n#####";
        assert!(matches!(
            parse_xsb_pack(deadlocked, "Deadlocked"),
            Err(PackError::InitialDeadlock { .. })
        ));

        // Unsolvable (walled-off box, no static freeze deadlock).
        let walled = "#######\n#@# $ #\n### . #\n#######";
        assert!(matches!(
            parse_xsb_pack(walled, "Walled"),
            Err(PackError::UnsolvableLevel { .. })
        ));
    }

    #[test]
    fn parse_xsb_pack_skip_invalid_mode_filters_bad_levels_cleanly() {
        let mixed = "; Title: Good One\n\
                     #####\n\
                     #.$ #\n\
                     # @ #\n\
                     #####\n\
                     \n\
                     ; Title: Walled Off\n\
                     #######\n\
                     #@# $ #\n\
                     ### . #\n\
                     #######\n\
                     \n\
                     ; Title: Good Two\n\
                     #####\n\
                     #.  #\n\
                     # $ #\n\
                     # @ #\n\
                     #####\n";

        assert!(matches!(
            parse_xsb_pack(mixed, "Mixed"),
            Err(PackError::UnsolvableLevel { index: 1, .. })
        ));

        let pack = parse_xsb_pack_with_mode(mixed, "Mixed", ValidationMode::SkipInvalid)
            .expect("skip-invalid keeps good levels");
        assert_eq!(pack.levels.len(), 2);
        assert_eq!(pack.levels[0].key, "pack_mixed_1");
        assert_eq!(pack.levels[0].name, "Good One");
        assert_eq!(pack.levels[1].key, "pack_mixed_2");
        assert_eq!(pack.levels[1].name, "Good Two");

        // All invalid -> EmptyPack even in SkipInvalid mode.
        let all_bad = "#######\n#@# $ #\n### . #\n#######\n";
        assert!(matches!(
            parse_xsb_pack_with_mode(all_bad, "AllBad", ValidationMode::SkipInvalid),
            Err(PackError::EmptyPack { .. })
        ));
    }

    #[test]
    fn parse_json_pack_round_trip_defaults_and_rejections() {
        let json = serde_json::json!({
            "pack_name": "Artisan JSON Pack",
            "levels": [
                {
                    "key": "custom_alpha",
                    "name": "Alpha Push",
                    "difficulty": "intro",
                    "xsb": "#####\n#.$ #\n# @ #\n#####"
                },
                {
                    "name": "Default Key & Tier",
                    "xsb": ["#####", "#.  #", "# $ #", "# @ #", "#####"]
                }
            ]
        })
        .to_string();

        let pack = parse_json_pack(&json).expect("valid JSON pack");
        assert_eq!(pack.name, "Artisan JSON Pack");
        assert_eq!(pack.levels.len(), 2);
        assert_eq!(pack.levels[0].key, "custom_alpha");
        assert_eq!(pack.levels[0].name, "Alpha Push");
        assert_eq!(pack.levels[0].difficulty, Difficulty::Intro);
        assert_eq!(pack.levels[0].par(), Some(4));

        assert_eq!(pack.levels[1].key, "pack_artisan_json_pack_2");
        assert_eq!(pack.levels[1].name, "Default Key & Tier");
        assert_eq!(pack.levels[1].difficulty, Difficulty::Beginner);
        assert!(pack.levels[1].par().is_some());

        // Malformed JSON.
        assert!(matches!(
            parse_json_pack("{not valid json"),
            Err(PackError::InvalidJson { .. })
        ));

        // Unknown difficulty.
        let bad_diff = serde_json::json!({
            "pack_name": "Bad Diff",
            "levels": [{ "name": "L1", "difficulty": "nightmare", "xsb": "#####\n#.$ #\n# @ #\n#####" }]
        })
        .to_string();
        assert!(matches!(
            parse_json_pack(&bad_diff),
            Err(PackError::InvalidLevel { .. })
        ));

        // Duplicate key.
        let dup_key = serde_json::json!({
            "pack_name": "Dup",
            "levels": [
                { "key": "same", "name": "A", "xsb": "#####\n#.$ #\n# @ #\n#####" },
                { "key": "same", "name": "B", "xsb": "#####\n#.  #\n# $ #\n# @ #\n#####" }
            ]
        })
        .to_string();
        assert!(matches!(
            parse_json_pack(&dup_key),
            Err(PackError::DuplicateKey { ref key }) if key == "same"
        ));

        // Unsolvable level rejected in strict mode, skipped in SkipInvalid mode.
        let with_unsolvable = serde_json::json!({
            "pack_name": "Partial",
            "levels": [
                { "name": "Walled", "xsb": "#######\n#@# $ #\n### . #\n#######" },
                { "name": "Solvable", "difficulty": "advanced", "xsb": "#####\n#.$ #\n# @ #\n#####" }
            ]
        })
        .to_string();
        assert!(matches!(
            parse_json_pack(&with_unsolvable),
            Err(PackError::UnsolvableLevel { .. })
        ));
        let lenient = parse_json_pack_with_mode(&with_unsolvable, ValidationMode::SkipInvalid)
            .expect("skip-invalid keeps solvable entry");
        assert_eq!(lenient.levels.len(), 1);
        assert_eq!(lenient.levels[0].name, "Solvable");
        assert_eq!(lenient.levels[0].difficulty, Difficulty::Advanced);
    }

    #[test]
    fn load_pack_from_path_and_discover_packs_in_temp_dir() {
        let tmp = TempDirGuard::new("discover");

        // Nonexistent dir returns empty vec cleanly.
        let missing_dir = tmp.path.join("does_not_exist");
        assert!(discover_packs_in_dir(&missing_dir).is_empty());

        // Write .xsb, .txt, .json, a broken .xsb, and an ignored .md file.
        let xsb_path = tmp.path.join("01_alpha.xsb");
        fs::write(&xsb_path, "; Title: Alpha\n#####\n#.$ #\n# @ #\n#####\n").unwrap();

        let txt_path = tmp.path.join("02_beta.txt");
        fs::write(&txt_path, "; Title: Beta\n#####\n#.  #\n# $ #\n# @ #\n#####\n").unwrap();

        let json_path = tmp.path.join("03_gamma.json");
        let gamma_json = serde_json::json!({
            "pack_name": "Gamma JSON",
            "levels": [
                {
                    "name": "G1",
                    "difficulty": "intermediate",
                    "xsb": "#####\n#.$ #\n# @ #\n#####"
                }
            ]
        })
        .to_string();
        fs::write(&json_path, gamma_json).unwrap();

        let bad_path = tmp.path.join("04_broken.xsb");
        fs::write(&bad_path, "#######\n#@# $ #\n### . #\n#######\n").unwrap();

        let ignored_path = tmp.path.join("README.md");
        fs::write(&ignored_path, "# ignored").unwrap();

        // Direct path checks.
        let loaded_xsb = load_pack_from_path(&xsb_path).expect("loads xsb");
        assert_eq!(loaded_xsb.name, "01_alpha");
        assert_eq!(loaded_xsb.source_path.as_deref(), Some(xsb_path.as_path()));
        assert_eq!(loaded_xsb.levels.len(), 1);

        let loaded_json = load_pack_from_path(&json_path).expect("loads json");
        assert_eq!(loaded_json.name, "Gamma JSON");
        assert_eq!(loaded_json.source_path.as_deref(), Some(json_path.as_path()));
        assert_eq!(loaded_json.levels[0].difficulty, Difficulty::Intermediate);

        // Unsupported format & missing file errors.
        assert!(matches!(
            load_pack_from_path(&ignored_path),
            Err(PackError::UnsupportedFormat { .. })
        ));
        assert!(matches!(
            load_pack_from_path(&tmp.path.join("missing.xsb")),
            Err(PackError::Io { .. })
        ));

        // Directory discovery: sorted order, ignores README.md, reports broken pack without aborting.
        let discovered = discover_packs_in_dir(&tmp.path);
        assert_eq!(discovered.len(), 4);
        assert_eq!(discovered[0].as_ref().unwrap().name, "01_alpha");
        assert_eq!(discovered[1].as_ref().unwrap().name, "02_beta");
        assert_eq!(discovered[2].as_ref().unwrap().name, "Gamma JSON");
        assert!(matches!(discovered[3], Err(PackError::UnsolvableLevel { .. })));

        // Display impl sanity check.
        let err_msg = discovered[3].as_ref().unwrap_err().to_string();
        assert!(err_msg.contains("unsolvable"));
    }

    #[test]
    fn non_ascii_pack_name_produces_deterministic_slug() {
        let xsb = "#####\n#.$ #\n# @ #\n#####";
        let a = parse_xsb_pack(xsb, "工坊挑战").expect("parses");
        let b = parse_xsb_pack(xsb, "工坊挑战").expect("parses");
        assert_eq!(a.levels[0].key, b.levels[0].key);
        assert!(a.levels[0].key.starts_with("pack_custom_"));
    }
}
