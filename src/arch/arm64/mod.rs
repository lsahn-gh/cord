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
        "stp    x19, x20, [sp, #-16]!",
        "stp    x21, x22, [sp, #-16]!",
        "stp    x23, x24, [sp, #-16]!",
        "stp    x25, x26, [sp, #-16]!",
        "stp    x27, x28, [sp, #-16]!",
        "stp    x29, x30, [sp, #-16]!",
        "mov    x2, sp",
        "str    x2, [x0]",
        "ldr    x2, [x1]",
        "mov    sp, x2",
        "ldp    x29, x30, [sp], #16",
        "ldp    x27, x28, [sp], #16",
        "ldp    x25, x26, [sp], #16",
        "ldp    x23, x24, [sp], #16",
        "ldp    x21, x22, [sp], #16",
        "ldp    x19, x20, [sp], #16",
        "ret"
    );
}

pub unsafe fn init_stack(top: usize, entry: usize) -> usize {
    let init = top - 96;
    unsafe {
        let sp = init as *mut usize;
        for i in 0..11 {
            *sp.add(i) = 0;
        }
        *sp.add(11) = entry;
    }
    init
}
