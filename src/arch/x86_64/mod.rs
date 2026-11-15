use std::arch::naked_asm;

#[repr(C)]
#[derive(Debug, Default)]
pub struct Context {
    pub(crate) sp: usize,
}

pub const STACK_ALIGN: usize = 16;

#[unsafe(naked)]
pub(super) unsafe extern "C" fn switch_to(
    from: *mut Context,
    to: *const Context,
) {
    naked_asm!(
        "push   rbp",
        "push   rbx",
        "push   r12",
        "push   r13",
        "push   r14",
        "push   r15",
        "mov    [rdi], rsp",
        "mov    rsp, [rsi]",
        "pop    r15",
        "pop    r14",
        "pop    r13",
        "pop    r12",
        "pop    rbx",
        "pop    rbp",
        "ret",
    );
}

pub unsafe fn init_stack(top: usize, entry: usize) -> usize {
    let init = top - 64;
    unsafe {
        let sp = init as *mut usize;
        for i in 0..6 {
            *sp.add(i) = 0;
        }
        *sp.add(6) = entry;
        *sp.add(7) = 0;
    }
    init
}
