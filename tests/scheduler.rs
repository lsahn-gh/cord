mod common;

use common::isolated;
use std::cell::{Cell, RefCell};
use std::hint::black_box;
use std::panic::catch_unwind;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<&'static str>>>;

fn new_log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn push(log: &Log, s: &'static str) {
    log.borrow_mut().push(s);
}

#[test]
fn idle_without_tasks_returns() {
    cord::sched::run();
}

#[test]
fn single_task_runs_once() {
    let log = new_log();
    let l = log.clone();
    cord::task::spawn(move || push(&l, "a"));
    cord::sched::run();
    assert_eq!(*log.borrow(), ["a"]);
}

#[test]
fn tasks_without_yield_run_in_fifo_order() {
    let log = new_log();
    let (a, b) = (log.clone(), log.clone());
    cord::task::spawn(move || push(&a, "a"));
    cord::task::spawn(move || push(&b, "b"));
    cord::sched::run();
    assert_eq!(*log.borrow(), ["a", "b"]);
}

#[test]
fn tasks_interleave_on_yield() {
    let log = new_log();
    let (a, b) = (log.clone(), log.clone());
    cord::task::spawn(move || {
        push(&a, "a1");
        cord::task::yields();
        push(&a, "a2");
    });
    cord::task::spawn(move || {
        push(&b, "b1");
        cord::task::yields();
        push(&b, "b2");
    });
    cord::sched::run();
    assert_eq!(*log.borrow(), ["a1", "b1", "a2", "b2"]);
}

#[test]
fn repeated_yields() {
    let count = Rc::new(RefCell::new(0));
    let c = count.clone();
    cord::task::spawn(move || {
        for _ in 0..100 {
            cord::task::yields();
            *c.borrow_mut() += 1;
        }
    });
    cord::sched::run();
    assert_eq!(*count.borrow(), 100);
}

#[test]
fn spawn_inside_task() {
    let log = new_log();
    let l = log.clone();
    cord::task::spawn(move || {
        push(&l, "outer");
        let l2 = l.clone();
        cord::task::spawn(move || push(&l2, "inner"));
    });
    cord::sched::run();
    assert_eq!(*log.borrow(), ["outer", "inner"]);
}

fn spawn_check(id: u64, ok: Rc<RefCell<i32>>) {
    cord::task::spawn(move || {
        let x = black_box([id, id * 3, id * 5, id * 7, id * 11, id * 13]);
        cord::task::yields();
        cord::task::yields();
        if black_box(x) == [id, id * 3, id * 5, id * 7, id * 11, id * 13] {
            *ok.borrow_mut() += 1;
        }
    });
}

#[test]
fn locals_survive_yield() {
    let ok = Rc::new(RefCell::new(0));
    for id in 0..4u64 {
        spawn_check(id, ok.clone());
    }
    cord::sched::run();
    assert_eq!(*ok.borrow(), 4);
}

#[test]
fn many_tasks() {
    let n = Rc::new(RefCell::new(0));
    for _ in 0..1000 {
        let n = n.clone();
        cord::task::spawn(move || {
            cord::task::yields();
            *n.borrow_mut() += 1;
        });
    }
    cord::sched::run();
    assert_eq!(*n.borrow(), 1000);
}

#[test]
fn tiny_stack_is_raised_to_minimum() {
    let log = new_log();
    let l = log.clone();
    cord::task::spawn_with_stack(0, move || {
        push(&l, "ran");
        cord::task::yields();
        push(&l, "back");
    });
    cord::sched::run();
    assert_eq!(*log.borrow(), ["ran", "back"]);
}

fn recurse(n: u32) -> u32 {
    let buf = black_box([n as u8; 64]);
    if n == 0 {
        buf[0] as u32
    } else {
        recurse(n - 1) + buf[0] as u32
    }
}

#[test]
fn recursion_with_yield() {
    let out = Rc::new(RefCell::new(0));
    let o = out.clone();
    cord::task::spawn_with_stack(256 * 1024, move || {
        let a = recurse(200);
        cord::task::yields();
        *o.borrow_mut() = a + recurse(200);
    });
    cord::sched::run();
    assert_eq!(*out.borrow(), 2 * recurse(200));
}

#[test]
fn panic_does_not_kill_other_tasks() {
    let log = new_log();
    let l = log.clone();
    cord::task::spawn(|| panic!("expected"));
    cord::task::spawn(move || push(&l, "survived"));
    cord::sched::run();
    assert_eq!(*log.borrow(), ["survived"]);
}

fn recurse_and_yield(id: u32, depth: u32) -> u32 {
    let buf = black_box([depth; 16]);
    if depth == 0 {
        cord::task::yields();
        return id;
    }
    let r = recurse_and_yield(id, depth - 1) + 1;
    // The frame must be intact after the switch.
    assert_eq!(black_box(buf), [depth; 16]);
    r
}

#[test]
fn yield_from_deep_recursion() {
    let handles: Vec<_> = [1000, 2000, 3000]
        .into_iter()
        .map(|id| {
            cord::task::spawn_with_stack(256 * 1024, move || {
                recurse_and_yield(id, 100)
            })
        })
        .collect();
    let got: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(got, [1100, 2100, 3100]);
}

#[test]
fn yield_outside_task_panics() {
    assert!(catch_unwind(cord::task::yields).is_err());
    // The scheduler must stay usable.
    assert_eq!(cord::task::spawn(|| 5).join().unwrap(), 5);
}

#[test]
fn run_can_be_called_again() {
    let log = new_log();
    for s in ["first", "second"] {
        let l = log.clone();
        cord::task::spawn(move || push(&l, s));
        cord::sched::run();
    }
    assert_eq!(*log.borrow(), ["first", "second"]);
}

#[test]
fn uneven_yield_counts() {
    let log = new_log();
    for steps in [&["a1"][..], &["b1", "b2"], &["c1", "c2", "c3"]] {
        let l = log.clone();
        cord::task::spawn(move || {
            for (i, s) in steps.iter().enumerate() {
                if i > 0 {
                    cord::task::yields();
                }
                push(&l, s);
            }
        });
    }
    cord::sched::run();
    assert_eq!(*log.borrow(), ["a1", "b1", "c1", "b2", "c2", "c3"]);
}

#[test]
fn spawned_task_goes_to_back_of_queue() {
    let log = new_log();
    let (a, b) = (log.clone(), log.clone());
    cord::task::spawn(move || {
        push(&a, "a");
        let c = a.clone();
        cord::task::spawn(move || push(&c, "c"));
    });
    cord::task::spawn(move || push(&b, "b"));
    cord::sched::run();
    assert_eq!(*log.borrow(), ["a", "b", "c"]);
}

#[test]
fn schedulers_are_independent_per_thread() {
    let ran = Rc::new(Cell::new(false));
    let r = ran.clone();
    cord::task::spawn(move || r.set(true));

    let other = std::thread::spawn(|| cord::task::spawn(|| 1).join().unwrap());
    assert_eq!(other.join().unwrap(), 1);
    assert!(!ran.get());

    cord::sched::run();
    assert!(ran.get());
}

// `run()` inside a task may either work or panic, but it must not free the
// stack of the running task.
#[test]
fn nested_run_inside_task() {
    isolated("nested_run_inside_task", || {
        let outer = cord::task::spawn(|| {
            let locals = black_box([7u64; 64]);
            cord::task::spawn(cord::task::yields);
            cord::sched::run();
            black_box(locals) == [7u64; 64]
        });
        if let Ok(intact) = outer.join() {
            assert!(intact);
        }
        assert_eq!(cord::task::spawn(|| 5).join().unwrap(), 5);
    });
}
