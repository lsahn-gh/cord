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
        "stp     d8,  d9, [sp, #-16]!",
        "stp    d10, d11, [sp, #-16]!",
        "stp    d12, d13, [sp, #-16]!",
        "stp    d14, d15, [sp, #-16]!",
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
        "ldp    d14, d15, [sp], #16",
        "ldp    d12, d13, [sp], #16",
        "ldp    d10, d11, [sp], #16",
        "ldp     d8,  d9, [sp], #16",
        "ret"
    );
}

pub unsafe fn init_stack(top: usize, entry: usize) -> usize {
    let init = top - 160;
    unsafe {
        let sp = init as *mut usize;
        for n in 0..20 {
            *sp.add(n) = 0;
        }
        *sp.add(1) = entry;
    }
    init
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_stack_builds_initial_frame() {
        const ENTRY: usize = 0x1234;

        // u128 makes the buffer 16-byte aligned, prefill to catch.
        let mut buf = [u128::MAX; 16];
        let top = buf.as_mut_ptr_range().end as usize;
        let sp = unsafe { init_stack(top, ENTRY) };
        assert_eq!(sp, top - 160);

        let frame = unsafe { *(sp as *const [usize; 20]) };
        let mut want = [0; 20];
        want[1] = ENTRY;
        assert_eq!(frame, want);
        assert_eq!(sp % STACK_ALIGN, 0);
    }
}
