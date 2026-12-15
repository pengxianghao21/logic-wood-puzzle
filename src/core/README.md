# Core Abstractions (`src/core`)

## Overview
Defines the shared, game-agnostic domain contracts and pure progression rules used across all puzzle plugins, the meta layer, and the UI shell in `logic-wood-puzzle`. It provides the plugin and canvas input traits (`GamePlugin`, `Game`), game/language enums, 4-level hint abstractions, deterministic difficulty scoring trait, and tier-based star/coin/deadlock/hint-cost math.

## Interface
- **Module & Re-exports** `[mod.rs:difficulty]`, `[mod.rs:progression]`: Declares `pub mod difficulty`, `hint`, `kinds`, `language`, `progression`, and `traits`; re-exports `HintProvider`, `HintResult`, `GameKind`, `Language`, `apply_tier_mult`, `deadlock_threshold`, `hint_cost`, `resolve_hint`, `star_from_hint_max`, `CompletionReport`, `HintLevel`, `MetaDelta`, `ProgressionSink`, `Tier`, `Game`, and `GamePlugin` at `crate::core` (`difficulty` items remain under `crate::core::difficulty`, and `tier_multiplier` remains under `crate::core::progression`).
- **Game & Plugin Traits** `[traits.rs:GamePlugin]`, `[traits.rs:Game]`:
  - `GamePlugin: Send + Sync + Debug` (`id() -> GameKind`, `display_name() -> &'static str`, `level_list() -> Vec<String>`).
  - `Game` (`type Message`, `type CanvasState: Default + Debug`, `handle_event(&self, &mut CanvasState, canvas::Event, Rectangle, mouse::Cursor) -> (canvas::event::Status, Option<Message>)`).
- **Core Enums** `[kinds.rs:GameKind]`, `[language.rs:Language]`:
  - `GameKind` (`Tiling`, `Memory`, `Sudoku`, `Sokoban`).
  - `Language` (`Chinese`, `English`, `Serialize`/`Deserialize`).
- **Hint Contracts** `[hint.rs:HintResult]`, `[hint.rs:HintProvider]`: `HintResult<T>` (`Ok(T)`, `DeadEnd`) and `HintProvider` with associated types `State`, `Highlight`, `Direction`, `ExactMove` and methods `key_decision_points(&self, &Self::State) -> HintResult<Vec<Self::Highlight>>` (L1), `direction_hint(&self, &Self::State) -> HintResult<Self::Direction>` (L2), `exact_hint(&self, &Self::State) -> HintResult<Self::ExactMove>` (L3), and `full_solution(&self, &Self::State) -> HintResult<Vec<Self::ExactMove>>` (L4).
- **Difficulty Contracts** `[difficulty.rs:DifficultyScore]`, `[difficulty.rs:DifficultyScorer]`, `[difficulty.rs:tier_from_scalar]`, `[difficulty.rs:TIER_SPROUT_MAX]`, `[difficulty.rs:TIER_ARTISAN_MAX]`: `DifficultyScore { pub scalar: f32, pub tier_hint: Tier, pub diagnostics: Vec<(Cow<'static, str>, f32)> }` (`Serialize`/`Deserialize`), `DifficultyScorer { type Level; fn score(&self, level: &Self::Level) -> DifficultyScore; }`, `tier_from_scalar(f32) -> Tier`, and thresholds `TIER_SPROUT_MAX = 0.40`, `TIER_ARTISAN_MAX = 0.70`.
- **Progression Types & Pure Functions** `[progression.rs:HintLevel]`, `[progression.rs:Tier]`, `[progression.rs:CompletionReport]`, `[progression.rs:MetaDelta]`, `[progression.rs:ProgressionSink]`, `[progression.rs:star_from_hint_max]`, `[progression.rs:tier_multiplier]`, `[progression.rs:deadlock_threshold]`, `[progression.rs:apply_tier_mult]`, `[progression.rs:hint_cost]`, `[progression.rs:resolve_hint]`:
  - `HintLevel` (`L1`, `L2`, `L3`, `L4`), `Tier` (`#[default] Sprout`, `Artisan`, `Master`, `Serialize`/`Deserialize`), `CompletionReport { pub level_key: String, pub elapsed_secs: f64, pub hint_count: u32, pub hint_max: Option<HintLevel>, pub tier: Tier }`, `MetaDelta { pub coins_earned: u32, pub exp_gained: u32, pub new_stars: u8, pub prev_stars: u8, pub leveled_up: bool, pub unlocked_region_ids: Vec<u32> }` (`Default`), and `ProgressionSink::complete_level(&mut self, report: CompletionReport) -> MetaDelta`.
  - Pure economy/policy helpers: `star_from_hint_max(Option<HintLevel>) -> u8`, `tier_multiplier(Tier) -> f64`, `apply_tier_mult(u32, Tier) -> u32`, `deadlock_threshold(Tier) -> Option<f64>` (idle seconds), `hint_cost(HintLevel, Tier) -> Option<u32>`, and `resolve_hint(HintLevel, Tier, u32) -> Option<HintLevel>`.

## Invariants
- **Scalar-to-Tier Mapping** `[difficulty.rs:tier_from_scalar]`: Non-finite scalars (`NaN`, `±Inf`) always map to `Tier::Master`; finite values `< 0.40` map to `Sprout`, `< 0.70` map to `Artisan`, and `>= 0.70` map to `Master`. `DifficultyScorer` implementations are expected to be deterministic offline scorers (`DifficultyScore::scalar` is documented as `0.0..=1.0`, not runtime-clamped).
- **Read-Only Hint Contract** `[hint.rs:HintProvider]`: Providers take `&self` and `&Self::State` without mutating state or checking tier/coin eligibility (callers resolve cost/tier via `progression` first); L1/L2 are cheap non-solver heuristics while L3/L4 re-solve from the current state and report unsolvable states via `HintResult::DeadEnd`.
- **Star & Earning Rules** `[progression.rs:star_from_hint_max]`, `[progression.rs:tier_multiplier]`, `[progression.rs:apply_tier_mult]`, `[progression.rs:CompletionReport]`:
  - `CompletionReport::hint_count` counts `L1..=L3` uses only (excluding `L4`), while `hint_max` records the highest hint used.
  - `star_from_hint_max` maps `None => 3`, `Some(L1 | L2) => 2`, `Some(L3) => 1`, `Some(L4) => 0`.
  - `tier_multiplier` returns `1.0` (`Sprout`/`Artisan`) or `1.5` (`Master`) for earning only (never costs); `apply_tier_mult` rounds via `f64::round()` before casting to `u32`.
- **Deadlock Thresholds** `[progression.rs:deadlock_threshold]`: Returns idle-second thresholds `Some(15.0)` for `Sprout`, `Some(30.0)` for `Artisan`, and `None` for `Master` (disabled).
- **Hint Pricing & Downgrade Policy** `[progression.rs:hint_cost]`, `[progression.rs:resolve_hint]`:
  - `L1` is `Some(0)` across all tiers; `Sprout` makes `L1..=L4` free (`Some(0)`); `Artisan` prices `L2 = Some(1)`, `L3 = Some(3)`, `L4 = Some(0)`; `Master` prices `L2 = Some(1)` and disables `L3`/`L4` (`None`).
  - `resolve_hint` never downgrades `L4` (`None` on `Master`, `Some(L4)` on `Sprout`/`Artisan` regardless of coins); `L1`/`L2`/`L3` step down `L3 -> L2 -> L1` to the highest tier-enabled affordable level and always fall back to `Some(L1)`.
- **Thread Safety & Pure Input Handling** `[traits.rs:GamePlugin]`, `[traits.rs:Game]`: Plugins must be `Send + Sync + Debug`; `Game::handle_event` borrows `&self` immutably, mutates `CanvasState`, and returns `(canvas::event::Status, Option<Self::Message>)` so state transitions are normally deferred via emitted messages to the UI update loop.

## Side Effects
- None

## Verification
- Run: `cargo test`
