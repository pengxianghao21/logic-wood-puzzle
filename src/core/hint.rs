// HintProvider trait — the four-level hint contract shared across games
// (LOG-8 Part 1 spec, §1). Each game implements it with its own `State` and
// output types; the UI layer resolves tier/cost via `resolve_hint`/`charge_hint`
// (progression.rs) BEFORE calling these methods, so the trait only computes
// hints and reports dead ends — it never gates on tier.

/// Outcome of a hint computation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HintResult<T> {
    /// A usable hint was produced.
    Ok(T),
    /// The current state is structurally unsolvable (a dead cell or a block
    /// with zero viable placements, or the solver returned `NoSolution`). The
    /// UI should suggest undoing rather than showing a hint.
    DeadEnd,
}

/// The four-level hint contract (LOG-8 §1). `HintLevel` is reused from
/// `progression.rs` so the cost/star machinery stays the single source of truth.
///
/// L1/L2 are cheap heuristics (most-constrained-variable); L3/L4 invoke the
/// solver. Each game picks its own `State` and output types via associated
/// types, so the trait stays game-agnostic without trait-objecting the outputs.
#[allow(dead_code)]
pub trait HintProvider {
    type State;
    type Highlight;
    type Direction;
    type ExactMove;

    /// L1 nudge: highlight the most-constrained region. Cheap, no solver.
    fn key_decision_points(&self, state: &Self::State) -> HintResult<Vec<Self::Highlight>>;

    /// L2 direction: reveal what to focus on next (e.g. block type), no position.
    fn direction_hint(&self, state: &Self::State) -> HintResult<Self::Direction>;

    /// L3 exact: reveal the next precise move. Re-solves from the CURRENT state.
    fn exact_hint(&self, state: &Self::State) -> HintResult<Self::ExactMove>;

    /// L4 auto-solve: the full solution sequence for animation. Re-solves current state.
    fn full_solution(&self, state: &Self::State) -> HintResult<Vec<Self::ExactMove>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_result_ok_and_dead_end() {
        assert_eq!(HintResult::Ok(5), HintResult::Ok(5));
        assert_ne!(HintResult::Ok(5), HintResult::DeadEnd);
        assert_eq!(HintResult::<u8>::DeadEnd, HintResult::DeadEnd);
    }
}
