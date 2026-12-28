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

#[unsafe(naked)]
unsafe extern "C" fn localizer() {
    naked_asm!(
        "mov    x29, xzr",
        "mov    x30, xzr",
        "br     x19"
    );
}

const NR_CALLEES: usize = 20;
const FRAME_SIZE: usize = size_of::<usize>() * NR_CALLEES;
const X30: usize = 1;
const X19: usize = 10;

pub fn stacker(top: usize, entry: usize) -> usize {
    let mut frame = [0; NR_CALLEES];
    frame[X30] = localizer as *const () as usize;
    frame[X19] = entry;

    let sp = top - FRAME_SIZE;
    unsafe { (sp as *mut [usize; NR_CALLEES]).write(frame) };
    sp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arch;

    #[test]
    fn init_stack_builds_initial_frame() {
        const ENTRY: usize = 0x1234;

        let mut buf = [u128::MAX; 16];
        let top = buf.as_mut_ptr_range().end as usize;
        let sp = arch::stacker(top, ENTRY);
        assert_eq!(sp, top - FRAME_SIZE);

        let frame = unsafe { *(sp as *const [usize; NR_CALLEES]) };
        let mut want = [0; NR_CALLEES];
        want[X30] = localizer as *const () as usize;
        want[X19] = ENTRY;
        assert_eq!(frame, want);
        assert_eq!(sp % STACK_ALIGN, 0);
    }
}
