# Meta Layer MVP Spec — logic-wood-puzzle Phase A

> Status: **Definitive** (PM 06-28 spec + 07-04 delta reconciled). This document is
> the sole implementation basis for LOG-9 Part 2. There are no open questions —
> the three reconciliation points and the three ⚠️ items are all resolved below.
>
> Related issues: LOG-5 (architecture / MetaState), LOG-6 (visual system),
> LOG-7 (difficulty scoring), LOG-8 (hint system), LOG-20 (Sokoban PRD).

---

## 0. Design principles

| Principle | Meaning | In this spec |
|-----------|---------|--------------|
| 老少咸宜 (all ages) | 5+ children can play, adults find challenge | Tier system (Sprout/Artisan/Master) + anti-scarcity |
| Anti-scarcity (防匮乏) | Never let the player get stuck or be unable to progress | Balance 0 still allows L1 nudge + L4 auto-solve; L4 advances unlock |
| Anti-grind (防刷) | Repeated actions cannot farm coins/exp | First-clear one-time, star-upgrade only diffs, L4 gives no reward |
| YAGNI | Phase A ships only the MVP, no speculative mechanisms | No coin sink (coins only enter, hint cost excepted), achievements stub only |
| Forward-compatible | Old saves never break | `version: u32` + all fields `#[serde(default)]`, no migration framework |

---

## 1. profile.json structure

Independent of the per-game `SaveData` (`SaveData` is deleted after load; profile
is **kept** after load).

```rust
#[derive(Serialize, Deserialize)]
struct Profile {
    version: u32,                          // current = 1; #[serde(default)]
    coins: u32,                            // wood-coin balance, initial 10
    exp: u32,                              // cumulative experience
    level: u32,                            // forest level = exp / 100 (persisted for UI convenience)
    stars: HashMap<String, u8>,            // best stars (0-3); L4 clears do not write
    cleared: HashSet<String>,              // cleared (incl. L4), drives next-level unlock
    first_clear: HashSet<String>,          // first *non-L4* clear, drives first-clear +3 coin bonus
    last_checkin: Option<NaiveDate>,       // most recent check-in date
    checkin_streak: u32,                   // consecutive check-in days
    achievements: Vec<String>,             // unlocked achievement IDs (Phase C; empty in Phase A)
}
```

**LevelKey** (semantic = game + mode + level). Serialization is a plain string.

> **Reconciliation (07-04 delta, ⚠️3):** PM recommends the `"game:mode:level"`
> format (e.g. `tiling:fullboard:1`); final form deferred to Rust Reviewer with
> the "no migration" preference taking priority. **Phase A implementation
> decision (Rust Dev):** reuse each game's existing `mode_key()` string
> (`"full"`, `"ladder_Level1"`, `"beginner"`, …) as the single LevelKey for both
> `best_times` and `profile.json`. Rationale: these keys are already unique per
> game+mode, so a single namespace avoids a parallel key space, requires no
> migration, and does not break existing `best_times.json` for current users.
> New games (Sokoban/Sudoku) and a future unified `game:mode:level` rename can
> land without migration because `stars`/`cleared`/`first_clear` are new maps —
> Reviewer may request the rename as a follow-up.

- **FreePlay (creative mode) does not trigger `complete_level()`** — it never
  enters stars/cleared/first_clear and gives no reward. Only FullBoard / Ladder
  completions go through the meta flow. (Already enforced at the tiling call
  sites via `mode != FreePlay` guards.)

**Version & compatibility (Rust Reviewer 🔴):**
- `version: u32`, current = 1.
- All fields `#[serde(default)]`: a missing field in an old save → default
  (empty collection / 0 / None).
- **No migration framework.** Fields are add-only; semantic changes bump
  `version` and add a new field.
- load/save profile: **does not delete** (unlike `SaveData`).

---

## 2. Wood-coin economy

### 2.1 Earning

| Source | Amount | Trigger | Anti-grind |
|--------|--------|---------|------------|
| First clear | +3 × tier_mult | first *non-L4* clear of a level | `first_clear` one-time |
| Star upgrade | +2 × (new−prev) × tier_mult | star rating increases | diff only, `max(0, new−prev)`, no repeat |
| Daily check-in | +5 | startup cross-day detection | same-day restart gives nothing |
| Streak check-in | day 7 extra +5 | `checkin_streak % 7 == 0` | broken streak resets |
| Achievement | +10 ~ +50 | unlock achievement | Phase C; one-time each |

**Initial balance = 10** wood coins (lets the player try a few L2/L3 hints).

**Coin formula** (in `complete_level()`):
```
coins_earned = (first_clear_bonus + star_upgrade_bonus) * tier_multiplier(tier)
first_clear_bonus  = if is_first_genuine_clear { 3 } else { 0 }
star_upgrade_bonus = max(0, new_stars - prev_stars) * 2
tier_multiplier    = Sprout ×1.0 | Artisan ×1.0 | Master ×1.5
```
- `tier_mult` applies to **earning** (first-clear + star-upgrade), **not** to cost.
- L4 clear: `new_stars=0` → `star_upgrade_bonus=0`; `is_first_genuine_clear=false`
  → `first_clear_bonus=0` → **coins_earned=0**.
- Rounding: `((base as f64) * tier_mult).round() as u32`. The only fractional case
  is Master ×1.5 on an odd base (e.g. first-clear base 3 → 4.5 → 5, round-half-up,
  player-friendly). All other products are integer-exact.

### 2.2 Cost (hint cost, by tier)

| Tier | L1 nudge | L2 direction | L3 exact | L4 auto-solve |
|------|----------|--------------|----------|---------------|
| Sprout (萌新) | free | free | free | free (0★) |
| Artisan (匠人) | free | −1 | −3 | free (0★) |
| Master (大师) | free | −1 | **disabled** | **disabled** |

- Cost is the **base value**, not multiplied by `tier_mult`.
- Sprout: everything free and unlimited (child-friendly, no economic pressure).
- Master: L3/L4 disabled (hardcore tier, rely on yourself).

### 2.3 Anti-scarcity

| Situation | Behavior |
|-----------|----------|
| Balance 0 + Sprout | everything free, no effect |
| Balance 0 + Artisan | L1/L4 free; L2/L3 insufficient → **downgrade** (L3→L2→L1) or disable |
| Balance 0 + Master | L1 free; L2 insufficient → disable; L3/L4 already disabled |
| Stuck | L4 auto-solve (Sprout/Artisan) always available → clears & advances, never locks |

Downgrade rule: player requests L3 but balance < 3 → automatically fire L2 (if
balance ≥ 1) or L1 (balance 0), with a UI toast "wood coins insufficient,
downgraded to nudge".

### 2.4 No sink (YAGNI)

Phase A has **no wood-coin sink** (no shop, no cosmetics, no revive). Coins only
enter; the only spend is hints. Phase B/C may add sinks once accumulation data
exists — do not build the empty scaffolding now.

---

## 3. Star system

> **Reconciliation (07-04 delta, 对账点 1):** The hint-based model (LOG-9 §3.1)
> wins and is **unified across all games**. Sokoban step-par is demoted to an
> "efficiency badge" (independent of stars/coins/exp, fed by the already-landed
> `MetaState::best_steps` / `record_steps()`). LOG-20's "2★ = step par" ruling is
> hereby superseded.

**Tiling has no par** (PM locked: multiple solutions are equivalent, par is
meaningless). Phase A stars are **purely hint-based**, never step/time.

### 3.1 Star ladder (unified, all games)

| Highest hint used this clear | Stars | Meaning |
|------------------------------|-------|---------|
| Zero hints (`hint_count == 0`) | 3 ⭐⭐⭐ | independent completion |
| L1 nudge only | 2 ⭐⭐ | reached standard |
| L2 direction (with/without L1) | 2 ⭐⭐ | reached standard |
| L3 exact (with/without L1/L2) | 1 ⭐ | barely completed |
| L4 auto-solve | 0 | saw the answer, not independent |

```
star_from_hint_max(h: Option<HintLevel>) -> u8:
    None      => 3
    Some(L1)  => 2
    Some(L2)  => 2
    Some(L3)  => 1
    Some(L4)  => 0   // L4 clear: system placed every block, player did not complete independently
```

### 3.2 Star rules

- **Never downgrades**: `stars[key] = max(prev_stars, new_stars)`. Replaying with
  more hints never lowers the recorded star.
- **L4 does not write stars**: L4 clear `new_stars=0`, not written (historical
  best preserved).
- Stars are written only when `new_stars > 0`.

---

## 4. L4 auto-solve semantics

> **⚠️1 resolved (PM):** `cleared` field approved. L4 advances unlock but gives no
> reward; `cleared` distinguishes "unlock clear" from "reward clear".
> `#[serde(default)]` keeps old saves compatible.

L4 auto-solve = the system plays the full solution and places every block for the
player → the level is complete.

| Field | L4 clear writes? | Reason |
|-------|------------------|--------|
| `cleared` | ✅ yes | advances next-level unlock (anti-scarcity: never stuck) |
| `first_clear` | ❌ no | saw the answer → not a genuine first clear → no +3 coin |
| `stars` | ❌ no | 0 stars, preserve historical best |
| coins/exp | 0 | no reward |

**Master tier disables L4** (hardcore). A stuck Master player cannot auto-solve to
advance.

> **⚠️2 resolved (PM):** keep Master L4 disabled. Master = hardcore positioning;
> a stuck player can drop tier and retry. Children on Sprout have everything free
> and are unaffected. Dropping tier is design intent, not a defect.

---

## 5. Tier system

A tier (Sprout/Artisan/Master) is chosen **per level before starting** (not a
global lock). A stuck player can drop tier and retry.

| Tier | Earn multiplier | Hint availability | Positioning |
|------|-----------------|-------------------|-------------|
| Sprout (萌新) | ×1.0 | L1-L4 all free, unlimited | 5+ children, zero pressure |
| Artisan (匠人) | ×1.0 | L1 free, L2 −1, L3 −3, L4 free (0★) | standard, has economy |
| Master (大师) | ×1.5 | L1 free, L2 −1, L3/L4 disabled | adult challenge, higher reward |

- `tier_mult` applies to **earning** (first-clear + star-upgrade), not cost.
- **LevelKey does not carry tier**: stars = cross-tier best. First-clear bonus is
  only the first *non-L4* clear (any tier) — changing tier does not re-grant it.
- Anti-grind: already `first_clear` → tier change replay gives no first-clear coin;
  star not improved → no star-upgrade coin.

> **Implementation status (updated 2026-12-15):** Collection Home now renders a
> live **Meta HUD** (coins, total stars, level/EXP, startup check-in streak +
> today's bonus) and an interactive **Tier switcher** (`Message::SelectTier` in
> `src/ui/mod.rs`). Tiling, Memory Match, and Sokoban all call
> `MetaState::complete_level(CompletionReport)` with the active `meta.tier`, and
> both Tiling and Memory hints route through `resolve_hint` + `meta.charge_hint`.
> `Profile::save` / `best_times.json` / `best_steps.json` use atomic writes, and
> `Profile::load` quarantines corrupt/unsupported profiles to `profile.json.corrupt`.

---

## 6. Experience & level

```
1 star = 10 exp
exp is only granted on star *upgrade diff*: exp_gain = max(0, new_stars - prev_stars) * 10
level = exp / 100 (integer division; `level` is persisted but derivable from exp)
```

- Replay with no star improvement → `exp_gain = 0` (anti-grind).
- L4 clear → `new_stars=0` → `exp_gain = 0`.
- Level-up triggers a region-unlock check (§8).

**Curve:** first clear 3★ = 30 exp; first 3 levels all 3★ = 90 exp ≈ level 1.
Early leveling is fast (strong positive feedback for children); later leveling
accumulates via star upgrades. Phase B may tune coefficients; Phase A uses this
simple linear curve.

---

## 7. Daily check-in

On GUI app start (`PuzzleApp::run_startup_checkin` → `MetaState::checkin_now`; skipped under `--smoke` and unit tests):
```
today = local_date()
match last_checkin:
    None                    => streak = 1; award 5
    Some(d) if today <= d   => no award (same-day restart or backwards clock)
    Some(d) if today == d+1 => streak += 1; award 5 + (streak % 7 == 0 ? 5 : 0)
    Some(d) otherwise       => streak = 1; award 5   // broken streak resets
last_checkin = Some(today)  // updated only when award > 0
```
- Cross-day detection uses **local date** (not UTC), so a timezone never causes a
  same-day double award.
- Days 7, 14, 21… award an extra +5 (total 10).
- A broken streak resets `streak` to 1 (not 0) and recounts.

---

## 8. Map skeleton (multi-region data structure, Phase A region 1 playable)

World = **Wisdom Forest (智慧森林)**, 3 regions (Phase A: only region 1 playable;
regions 2/3 are data-structure stubs):

| Region | Name | Difficulty | Unlock condition | Phase A |
|--------|------|-----------|------------------|---------|
| 1 | 萌芽林 (Sprout Grove) | Sprout-leaning | default unlocked | ✅ playable |
| 2 | 匠人谷 (Artisan Valley) | Artisan-leaning | level ≥ 5 AND region-1 stars ≥ 12 | 🔒 skeleton |
| 3 | 大师峰 (Master Peak) | Master-leaning | level ≥ 12 AND region-2 stars ≥ 18 | 🔒 skeleton |

```rust
struct Region {
    id: u32,
    name: Cow<'static, str>,
    unlock: UnlockReq,              // Level(u32) | Stars{region, count} | And(...)
    levels: Vec<LevelEntry>,        // Phase A: region 1 filled, 2/3 empty
}
struct LevelEntry {
    key: String,                    // the LevelKey (see §1)
    display_name: Cow<'static, str>,
}
struct WorldMap {
    regions: Vec<Region>,           // order = unlock order
}
```
- Unlock check runs at the end of `complete_level()` via
  `check_region_unlocks(level, stars)`.
- Phase A: region 1 holds the current levels; regions 2/3 have `levels: vec![]`
  with unlock conditions pre-seeded but not triggerable (thresholds tunable).
- Single-region view: UI renders only the current playable region + a "🔒 coming
  soon" placeholder for the next region.

---

## 9. Completion flow (`complete_level` single entry point)

> Rust Reviewer 🟡: the old `record_completion()` was duplicated at two sites.
> This spec requires a **single `complete_level()`** entry (the refactored
> `ProgressionSink`); coin/star/exp logic lives only here to prevent drift.
>
> **Reconciliation (07-04 delta, 对账点 3):** the landed `ProgressionSink` trait
> (post PR #7) was `fn record_completion(&mut self, key: &str, elapsed_secs: f64)`
> — only key + time. **Part 2 extends it.** Rust Dev decides the shape; PM mandates
> only the data that must be carried: `level_key`, `elapsed`, `hint_count`,
> `hint_max: Option<HintLevel>` (None = zero hints; Some(L4) = auto-solve clear),
> `tier`.

**Implemented trait shape (Rust Dev decision):**
```rust
pub trait ProgressionSink {
    fn complete_level(&mut self, report: CompletionReport) -> MetaDelta;
}
pub struct CompletionReport {
    pub level_key: String,
    pub elapsed_secs: f64,
    pub hint_count: u32,          // L1+L2+L3 total uses (L4 not counted)
    pub hint_max: Option<HintLevel>,
    pub tier: Tier,
}
pub struct MetaDelta {
    pub coins_earned: u32,
    pub exp_gained: u32,
    pub new_stars: u8,
    pub prev_stars: u8,
    pub leveled_up: bool,
    pub unlocked_region_ids: Vec<u32>,
}
```
A single typed argument is type-safe and makes the call sites self-documenting.
`MetaDelta` carries only primitives + region IDs so the trait stays free of
meta-layer types (no circular dependency).

**`complete_level` algorithm:**
```
fn complete_level(report):
    key = report.level_key
    prev_stars = stars.get(key).unwrap_or(0)
    new_stars = star_from_hint_max(report.hint_max)   // §3.1

    # 1. best_times (skipped on L4 auto-solve or invalid elapsed_secs)
    if report.hint_max != Some(L4) && report.elapsed_secs.is_finite() && report.elapsed_secs >= 0.0:
        best_times[key] = min(prev_best, report.elapsed_secs)

    # 2. cleared (incl. L4, drives unlock)
    cleared.insert(key)

    # 3. stars (never downgrades, L4 does not write)
    if new_stars > 0:
        stars.insert(key, max(prev_stars, new_stars))

    # 4. first_clear (first non-L4 clear)
    is_first_genuine = !first_clear.contains(key) && report.hint_max != Some(L4)
    if is_first_genuine:
        first_clear.insert(key)

    # 5. coins (anti-grind: first-clear one-time + star-upgrade diff)
    star_gain = max(0, new_stars as i32 - prev_stars as i32)
    base = (if is_first_genuine {3} else {0}) + star_gain * 2
    coins_earned = round(base * tier_multiplier(report.tier))
    coins += coins_earned

    # 6. experience (star-upgrade portion only)
    exp += star_gain * 10
    leveled_up = (exp / 100) > level
    level = exp / 100

    # 7. region unlock
    unlocked = check_region_unlocks(level, stars)

    return MetaDelta { coins_earned, exp_gained: star_gain*10, new_stars, prev_stars, leveled_up, unlocked }
```
`MetaDelta` is returned to the UI for completion feedback (coin/star/exp floaters,
level-up animation, unlock toast). Phase A UI consumes a subset; the rest is
ready for Phase B.

---

## 10. Hint cost wiring (coordinated with LOG-8)

`RequestHint` deducts by `hint_level` and tier (LOG-8 integration):

| hint_level | Sprout | Artisan | Master | Insufficient (Artisan) |
|------------|--------|---------|--------|------------------------|
| L1 nudge | free | free | free | always available |
| L2 direction | free | −1 | −1 | disable |
| L3 exact | free | −3 | disabled | downgrade to L2 or L1 |
| L4 auto-solve | free | free | disabled | always available (0★) |

- Deduction happens **at hint request time** (not at completion). Completion only
  computes earning; cost was already paid at request.
- Downgrade: insufficient balance for a higher hint → auto-downgrade to the
  highest level the balance can afford, UI toasts "wood coins insufficient,
  downgraded".
- Hint usage counts toward `hint_count` / `hint_max`, driving §3 stars.

> **Live wiring status (updated 2026-12-15):** `hint_cost`, `resolve_hint`, and
> `MetaState::charge_hint` are live in `src/ui/mod.rs` for both Tiling Puzzle
> (`handle_request_hint` / `handle_request_solution`) and Memory Match
> (`handle_memory_hint` / `MemoryAutoSolve`), driven by the Collection Home Tier
> switcher (`meta.tier`). Sokoban does not have a hint provider yet.

---

## 11. Achievement system stub (Phase C)

Phase A defines only the interface + data structure; **no achievement activates**.

```rust
struct AchievementDef {
    id: Cow<'static, str>,
    name: Cow<'static, str>,
    description: Cow<'static, str>,
    reward_coins: u32,           // 10 ~ 50
    condition: AchievementCondition,  // Phase C enum
}
trait AchievementEngine {
    fn check(&self, profile: &Profile, event: &GameEvent) -> Vec<&AchievementDef>;
}
```
- `profile.achievements: Vec<String>` stores unlocked IDs.
- Phase C fills concrete achievements (e.g. "first-clear 10 levels +10", "zero-hint
  clear 5 levels +30", "7-day streak +20").
- Phase A: `AchievementEngine::check` returns empty; the interface is in place for
  Phase C. (Not implemented in this PR — the `achievements` field on `Profile` is
  the stub; the engine lands with Phase C.)

---

## 12. Accessibility foundation (references LOG-6, not defined here)

The meta layer **only stores state** (tier preference, stars, coins). The
following belong to the LOG-6 visual system spec:
- color-blind palette (deuteranopia/protanopia safe)
- five-dimension ability color + shape double-coding
- pre-literate onboarding (icon-only)
- interaction affordance (drag vs click unified)
- WCAG AA contrast / font size

Meta-layer UI (coin/star/level display) must follow LOG-6 color & font rules, but
the state structure lives in this spec.

---

## 13. Phase division

| Item | Phase A (this issue) | Phase B | Phase C |
|------|---------------------|---------|---------|
| profile.json | ✅ all fields | — | — |
| wood-coin economy | ✅ earning + hint cost | sink (shop/cosmetics) | — |
| stars | ✅ unified hint-based (all games) | efficiency badges (e.g. Sokoban `best_steps` vs par, separate from stars) | — |
| exp/level | ✅ linear curve | curve tuning | — |
| check-in | ✅ cross-day + streak | monthly calendar rewards | — |
| map | ✅ region 1 playable + 2/3 skeleton | region 2/3 level fill | — |
| achievements | stub field | — | ✅ implemented |
| tier | ✅ three tiers + multipliers | — | — |

---

## 14. Acceptance criteria (Phase A)

1. Clear a level (non-L4) → coins/stars/exp increase correctly; replay with no
   star improvement → no coin/exp granted.
2. L4 auto-solve clear → `cleared` written, `first_clear`/`stars` not written,
   coins/exp = 0, next level unlocked.
3. Cross-day startup → check-in awards 5; 7th consecutive day → awards 10;
   same-day restart → no repeat; broken streak → streak resets to 1.
4. Balance 0 (Artisan) → L1 + L4 triggerable; L2/L3 insufficient → downgrade or
   disable. *(Logic verified by unit test; live UI wiring pending tier-selection.)*
5. Sprout tier hints all free; Master tier L3/L4 disabled, L2 −1; Master
   first-clear ×1.5 multiplier. *(Logic verified by unit test.)*
6. `profile.json` carries `version: u32`; old save missing fields →
   `#[serde(default)]` no error; profile load does not delete.
7. Map data structure supports multiple regions; Phase A only region 1 playable,
   regions 2/3 placeholder.
8. `complete_level()` single entry point; no `record_completion` double-write.
9. `cargo fmt --check && cargo clippy -- -D warnings && cargo test` zero regression.

**Required unit tests:** coin formula (first-clear / star-upgrade / repeat / L4),
check-in cross-day (streak / broken / same-day), anti-grind (replay no grant),
insufficient-balance downgrade, stars never downgrade, tier multiplier.

---

## 15. Reconciliation log (07-04 delta)

1. **Star model conflict (LOG-9 vs LOG-20):** hint-based model wins, unified across
   all games. Sokoban step-par → efficiency badge (fed by `best_steps`), not stars.
2. **LevelKey cross-game:** `GameMode` extended conceptually (Tiling FullBoard/
   Ladder/FreePlay; Memory grid sizes; Sokoban Classic; Sudoku grids). Serialization
   string, forward-compatible. Phase A reuses existing `mode_key()` strings (§1).
3. **ProgressionSink trait:** extended to carry `CompletionReport` (§9). Trait shape
   is Rust Dev's decision; PM mandates only the carried data.
4. **⚠️1 `cleared` field:** ✅ approved.
5. **⚠️2 Master L4 stuck risk:** ✅ keep disabled; dropping tier is intended.
6. **⚠️3 LevelKey serialization:** PM recommends `"game:mode:level"`; Reviewer
   decides. Phase A keeps existing keys (no migration, §1).

`MetaState::record_steps()` + `best_steps` (landed for Sokoban, not in original
spec) is **retained** — it feeds the efficiency badge and does not enter star math.
