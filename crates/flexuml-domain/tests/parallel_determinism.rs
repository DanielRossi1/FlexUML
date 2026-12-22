//! Layout must not depend on the number of worker threads.

#[path = "fixtures/benchmarks.rs"]
mod benchmarks;

use flexuml_domain::layout::with_thread_count;
use flexuml_domain::{auto_layout, LayoutDirection, LayoutOptions};

#[test]
fn threads_do_not_change_the_layout() {
    let options = LayoutOptions::default();
    for fixture in benchmarks::all() {
        let run = |threads| {
            with_thread_count(threads, || {
                auto_layout(&fixture.diagram, &options, LayoutDirection::LeftToRight)
            })
        };
        let sequential = format!("{:?}", run(1));
        for threads in [2, 4, 8] {
            assert_eq!(
                sequential,
                format!("{:?}", run(threads)),
                "{}: {threads} threads differ from 1",
                fixture.name
            );
        }
    }
}
