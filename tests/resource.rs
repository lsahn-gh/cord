use cord::sched::run;
use cord::task::{spawn, yields};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountDrop(Arc<AtomicUsize>);

impl Drop for CountDrop {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn counter() -> (Arc<AtomicUsize>, CountDrop) {
    let n = Arc::new(AtomicUsize::new(0));
    (n.clone(), CountDrop(n))
}

#[test]
fn captures_dropped_after_completion() {
    let (n, guard) = counter();
    let _h = spawn(move || {
        let _guard = guard;
        yields();
    });
    assert_eq!(n.load(Ordering::SeqCst), 0);
    run();
    assert_eq!(n.load(Ordering::SeqCst), 1);
}

#[test]
fn captures_dropped_on_panic() {
    let (n, guard) = counter();
    let _h = spawn(move || {
        let _guard = guard;
        yields();
        panic!("expected");
    });
    run();
    assert_eq!(n.load(Ordering::SeqCst), 1);
}

#[test]
fn unjoined_result_is_dropped() {
    // Handle dropped after the task has completed.
    let (n, guard) = counter();
    let h = spawn(move || guard);
    run();
    assert_eq!(n.load(Ordering::SeqCst), 0);
    drop(h);
    assert_eq!(n.load(Ordering::SeqCst), 1);

    // Handle dropped before the task runs.
    let (n, guard) = counter();
    drop(spawn(move || guard));
    run();
    assert_eq!(n.load(Ordering::SeqCst), 1);
}

#[test]
fn unstarted_task_captures_dropped_on_thread_exit() {
    let (n, guard) = counter();
    std::thread::spawn(move || {
        spawn(move || {
            let _guard = guard;
            unreachable!("the scheduler never runs on this thread");
        });
    })
    .join()
    .unwrap();
    assert_eq!(n.load(Ordering::SeqCst), 1);
}
