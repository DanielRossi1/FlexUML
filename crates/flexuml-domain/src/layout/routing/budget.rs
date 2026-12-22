//! A work budget for one layout or routing run, counted in search states and
//! never in time, so that the same diagram always gives the same result. The
//! diagrams people draw stay far below it. A dense one that reaches it keeps
//! the best result so far and draws what is left with quick draft routes.

use std::cell::Cell;

/// States one run may expand before it turns to drafts.
pub(super) const RUN: usize = 6_000_000;
/// States each draft route may still expand.
pub(super) const DRAFT_LIMIT: usize = 6_000;

thread_local! {
    static LEFT: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Runs `f` under a budget of its own. Inside another run it shares that one.
pub(in crate::layout) fn scoped<R>(f: impl FnOnce() -> R) -> R {
    if LEFT.with(Cell::get).is_some() {
        return f();
    }
    // The guard clears the budget even when `f` panics.
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            LEFT.with(|left| left.set(None));
        }
    }
    let _clear = Clear;
    LEFT.with(|left| left.set(Some(RUN)));
    f()
}

pub(super) fn spend(states: usize) {
    LEFT.with(|left| left.set(left.get().map(|n| n.saturating_sub(states))));
}

/// True once the current run has used up its budget.
pub(in crate::layout) fn exhausted() -> bool {
    LEFT.with(|left| left.get() == Some(0))
}
