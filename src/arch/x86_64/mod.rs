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

const NR_CALLEES: usize = 6;
const FRAME_SIZE: usize = size_of::<usize>() * NR_CALLEES;
const RBP: usize = 5;

pub fn stacker(top: usize, entry: usize) -> usize {
    let mut frame = [0; NR_CALLEES];
    frame[RBP] = entry;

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
        want[RBP] = ENTRY;
        assert_eq!(frame, want);
        assert_eq!(sp % STACK_ALIGN, 0);
    }
}
