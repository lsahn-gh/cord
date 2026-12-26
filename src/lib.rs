mod arch;

use arch::{Context, context_switch};

use std::alloc::{Layout, alloc, dealloc, handle_alloc_error};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;

pub const DEFAULT_STACK_SIZE: usize = 64 * 1024;

struct Scheduler {
    ctx: Context,
    rq: VecDeque<Box<Task>>,
    current: Option<Box<Task>>,
    done: Option<Box<Task>>,
}

thread_local! {
    static SCHEDULER: RefCell<Scheduler> = RefCell::new(Scheduler {
        ctx: Context::default(),
        rq: VecDeque::new(),
        current: None,
        done: None,
    });
}

// Do not switch inside closures in order to borrow!
fn with_sched<R>(f: impl FnOnce(&mut Scheduler) -> R) -> R {
    SCHEDULER.with(|s| f(&mut s.borrow_mut()))
}

impl Scheduler {
    fn dispatch(&mut self) -> Option<(*mut Context, *const Context)> {
        self.done = None;

        let next = self.rq.pop_front()?;
        let to = &next.ctx as *const Context;
        self.current = Some(next);

        Some((&mut self.ctx as *mut Context, to))
    }
}

extern "C" fn trampoline() -> ! {
    if let Some(closure) =
        with_sched(|s| s.current.as_mut().unwrap().closure.take())
    {
        let _ = catch_unwind(AssertUnwindSafe(closure));
    }

    let mut from = Context::default();
    let to = with_sched(|s| {
        let curr = s.current.take().unwrap();
        s.done = Some(curr);
        &s.ctx as *const Context
    });

    context_switch(&mut from, to);

    unreachable!("Never should be here!");
}

struct Task {
    ctx: Context,
    stack: *mut u8,
    layout: Layout,
    closure: Option<Box<dyn FnOnce()>>,
}

impl Task {
    const MIN_STACK_SIZE: usize = 8 * 1024;

    fn new<F>(stack_size: usize, f: F) -> Self
    where
        F: FnOnce() + 'static,
    {
        let size = stack_size
            .max(Self::MIN_STACK_SIZE)
            .checked_next_multiple_of(arch::STACK_ALIGN)
            .expect("invalid stack size");
        let layout = Layout::from_size_align(size, arch::STACK_ALIGN)
            .expect("invalid the alignment");
        let stack = NonNull::new(unsafe { alloc(layout) })
            .unwrap_or_else(|| handle_alloc_error(layout))
            .as_ptr();
        let top = (stack as usize) + size;
        let init =
            unsafe { arch::init_stack(top, trampoline as *const () as usize) };

        Self {
            ctx: Context { sp: init },
            stack,
            layout,
            closure: Some(Box::new(f)),
        }
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        unsafe {
            dealloc(self.stack, self.layout);
        }
    }
}

pub mod task {
    use crate::DEFAULT_STACK_SIZE;
    use crate::{Context, context_switch};
    use crate::{Task, with_sched};

    use std::cell::RefCell;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::rc::Rc;
    use std::thread::Result as ThreadResult;

    pub struct JoinHandle<T> {
        slot: Rc<RefCell<Option<ThreadResult<T>>>>,
    }

    impl<T> JoinHandle<T> {
        pub fn is_finished(&self) -> bool {
            self.slot.borrow().is_some()
        }

        fn try_join(&self) -> Option<ThreadResult<T>> {
            self.slot.borrow_mut().take()
        }

        pub fn join(self) -> ThreadResult<T> {
            loop {
                if let Some(r) = self.try_join() {
                    return r;
                }
                if with_sched(|s| s.current.is_some()) {
                    yields();
                } else {
                    crate::sched::run();
                    return self.try_join().expect("task never completed");
                }
            }
        }
    }

    pub fn spawn<F, T>(f: F) -> JoinHandle<T>
    where
        F: FnOnce() -> T + 'static,
        T: 'static,
    {
        spawn_with_stack(DEFAULT_STACK_SIZE, f)
    }

    pub fn spawn_with_stack<F, T>(size: usize, f: F) -> JoinHandle<T>
    where
        F: FnOnce() -> T + 'static,
        T: 'static,
    {
        let slot1 = Rc::new(RefCell::new(None));
        let slot2 = slot1.clone();

        let task = Task::new(size, move || {
            let r = catch_unwind(AssertUnwindSafe(f));
            *slot2.borrow_mut() = Some(r);
        });

        with_sched(|s| s.rq.push_back(Box::new(task)));
        JoinHandle { slot: slot1 }
    }

    pub fn yields() {
        let (from, to) = with_sched(|s| {
            let curr = s.current.take().unwrap();
            s.rq.push_back(curr);

            let curr = s.rq.back_mut().unwrap();
            (&mut curr.ctx as *mut Context, &s.ctx as *const Context)
        });

        context_switch(from, to);
    }
}

pub mod sched {
    use crate::context_switch;
    use crate::with_sched;

    pub fn run() {
        assert!(
            with_sched(|s| s.current.is_none()),
            "cord::sched::run() is called inside a task"
        );

        while let Some((from, to)) = with_sched(|s| s.dispatch()) {
            context_switch(from, to);
        }
    }
}
