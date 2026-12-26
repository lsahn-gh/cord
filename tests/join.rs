use cord::sched::run;
use cord::task::{spawn, yields};
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn join_returns_value() {
    let h = spawn(|| String::from("done"));
    run();
    assert_eq!(h.join().unwrap(), "done");
}

#[test]
fn join_drives_scheduler() {
    let h = spawn(|| {
        yields();
        42
    });
    assert_eq!(h.join().unwrap(), 42);
}

#[test]
fn join_inside_task() {
    let outer = spawn(|| {
        let inner = spawn(|| {
            yields();
            yields();
            20
        });
        inner.join().unwrap() + 1
    });
    assert_eq!(outer.join().unwrap(), 21);
}

#[test]
fn join_in_reverse_order() {
    let handles: Vec<_> = (0..5)
        .map(|i| {
            spawn(move || {
                yields();
                i
            })
        })
        .collect();
    for (i, h) in handles.into_iter().enumerate().rev() {
        assert_eq!(h.join().unwrap(), i);
    }
}

#[test]
fn join_returns_err_on_panic() {
    let h = spawn(|| -> i32 { panic!("boom") });
    let payload = h.join().unwrap_err();
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"boom"));
}

#[test]
fn is_finished_keeps_result() {
    let h = spawn(|| 1);
    assert!(!h.is_finished());
    run();
    assert!(h.is_finished());
    assert!(h.is_finished());
    assert_eq!(h.join().unwrap(), 1);
}

#[test]
fn is_finished_inside_task() {
    let outer = spawn(|| {
        let inner = spawn(|| {
            yields();
            1
        });
        assert!(!inner.is_finished());
        yields();
        assert!(!inner.is_finished());
        yields();
        assert!(inner.is_finished());
        inner.join().unwrap()
    });
    assert_eq!(outer.join().unwrap(), 1);
}

#[test]
fn is_finished_after_panic() {
    let h = spawn(|| -> i32 { panic!("boom") });
    run();
    assert!(h.is_finished());
    assert!(h.join().is_err());
}

#[test]
fn dropped_handle_still_runs_task() {
    let ran = Rc::new(Cell::new(false));
    let r = ran.clone();
    drop(spawn(move || r.set(true)));
    run();
    assert!(ran.get());
}
