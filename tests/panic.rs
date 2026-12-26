use cord::sched::run;
use cord::task::{spawn, yields};
use std::panic::catch_unwind;

#[test]
fn panic_after_yield_is_contained() {
    let bad = spawn(|| {
        yields();
        panic!("expected");
    });
    let good = spawn(|| {
        yields();
        yields();
        7
    });
    run();
    assert!(bad.join().is_err());
    assert_eq!(good.join().unwrap(), 7);
}

#[test]
fn catch_unwind_across_yield() {
    let a = spawn(|| {
        let r = catch_unwind(|| {
            yields();
            panic!("expected");
        });
        yields();
        r.is_err()
    });
    let b = spawn(|| {
        yields();
        yields();
        7
    });
    assert!(a.join().unwrap());
    assert_eq!(b.join().unwrap(), 7);
}

// While the unwinding task is suspended, `std::thread::panicking()` is currently
// true in the other tasks as well. Whether that is acceptable is undecided, so
// it is deliberately not asserted here.
#[test]
fn yield_in_drop_during_unwind() {
    struct YieldOnDrop;
    impl Drop for YieldOnDrop {
        fn drop(&mut self) {
            yields();
        }
    }

    let bad = spawn(|| {
        let _y = YieldOnDrop;
        panic!("expected");
    });
    let good = spawn(|| {
        yields();
        7
    });
    run();
    assert!(bad.join().is_err());
    assert_eq!(good.join().unwrap(), 7);
}
