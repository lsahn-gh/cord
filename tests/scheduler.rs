use std::cell::RefCell;
use std::hint::black_box;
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
