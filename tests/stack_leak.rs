// Kept in its own file because it installs a global allocator.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

// Unusual size, so that only task stacks are counted.
const STACK_SIZE: usize = 80 * 1024 + 16;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);
static FREED: AtomicUsize = AtomicUsize::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == STACK_SIZE {
            ALLOCATED.fetch_add(1, Ordering::SeqCst);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if layout.size() == STACK_SIZE {
            FREED.fetch_add(1, Ordering::SeqCst);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn stacks_are_freed() {
    for i in 0..100 {
        cord::task::spawn_with_stack(STACK_SIZE, move || {
            cord::task::yields();
            if i % 10 == 0 {
                panic!("expected");
            }
        });
    }
    assert_eq!(ALLOCATED.load(Ordering::SeqCst), 100);
    assert_eq!(FREED.load(Ordering::SeqCst), 0);
    cord::sched::run();
    assert_eq!(ALLOCATED.load(Ordering::SeqCst), 100);
    assert_eq!(FREED.load(Ordering::SeqCst), 100);
}
