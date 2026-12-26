mod common;

use common::isolated;
use cord::task::{spawn, spawn_with_stack, yields};
use std::arch::naked_asm;
use std::hint::black_box;
use std::panic::catch_unwind;

#[test]
fn unaligned_stack_size() {
    for extra in [1, 7, 8, 15, 17] {
        let h = spawn_with_stack(16 * 1024 + extra, move || {
            yields();
            extra
        });
        assert_eq!(h.join().unwrap(), extra);
    }
}

#[test]
fn invalid_layout_size_panics() {
    assert!(
        catch_unwind(|| spawn_with_stack(isize::MAX as usize, || ())).is_err()
    );
}

// Without overflow checks (release) the size must not wrap around to 0.
#[test]
fn huge_stack_size_is_rejected() {
    isolated("huge_stack_size_is_rejected", || {
        assert!(catch_unwind(|| spawn_with_stack(usize::MAX, || ())).is_err());
    });
}

/// Returns the caller's stack pointer at the call site.
#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
extern "C" fn caller_sp() -> usize {
    naked_asm!("mov x0, sp", "ret");
}

#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
extern "C" fn caller_sp() -> usize {
    naked_asm!("lea rax, [rsp + 8]", "ret");
}

#[test]
fn stack_is_16_byte_aligned() {
    for size in [0, 16 * 1024 + 1, 64 * 1024] {
        let h = spawn_with_stack(size, || {
            let before = caller_sp();
            yields();
            (before, caller_sp())
        });
        let (before, after) = h.join().unwrap();
        assert_eq!(before % 16, 0);
        assert_eq!(after % 16, 0);
    }
}

// The compiler may keep these in callee-saved FP registers across `yields()`
// (d8-d15 on aarch64). It does so only when optimizing: run with `--release`.
#[inline(never)]
fn sum_across_yields(seed: f64) -> f64 {
    let a = black_box(seed);
    let b = black_box(seed * 3.0);
    let c = black_box(seed * 5.0);
    let d = black_box(seed * 7.0);
    yields();
    let s = a + b * 2.0 + c * 3.0 + d * 4.0;
    yields();
    s + a + b + c + d
}

#[test]
fn float_locals_survive_yield() {
    let handles: Vec<_> = (1..5)
        .map(|i| spawn(move || sum_across_yields(i as f64)))
        .collect();
    let got: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(got, [66.0, 132.0, 198.0, 264.0]);
}

extern "C" fn yield_hook() {
    yields();
}

#[cfg(target_arch = "aarch64")]
const NREGS: usize = 11;
#[cfg(target_arch = "x86_64")]
const NREGS: usize = 6;

/// Loads `regs` into the integer callee-saved registers, yields, and stores
/// the registers back into `regs`.
#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
unsafe extern "C" fn probe_regs(regs: *mut [u64; NREGS]) {
    naked_asm!(
        "stp    x29, x30, [sp, #-112]!",
        "stp    x19, x20, [sp, #16]",
        "stp    x21, x22, [sp, #32]",
        "stp    x23, x24, [sp, #48]",
        "stp    x25, x26, [sp, #64]",
        "stp    x27, x28, [sp, #80]",
        "str    x0, [sp, #96]",
        "ldp    x19, x20, [x0]",
        "ldp    x21, x22, [x0, #16]",
        "ldp    x23, x24, [x0, #32]",
        "ldp    x25, x26, [x0, #48]",
        "ldp    x27, x28, [x0, #64]",
        "ldr    x29, [x0, #80]",
        "bl     {hook}",
        "ldr    x9, [sp, #96]",
        "stp    x19, x20, [x9]",
        "stp    x21, x22, [x9, #16]",
        "stp    x23, x24, [x9, #32]",
        "stp    x25, x26, [x9, #48]",
        "stp    x27, x28, [x9, #64]",
        "str    x29, [x9, #80]",
        "ldp    x19, x20, [sp, #16]",
        "ldp    x21, x22, [sp, #32]",
        "ldp    x23, x24, [sp, #48]",
        "ldp    x25, x26, [sp, #64]",
        "ldp    x27, x28, [sp, #80]",
        "ldp    x29, x30, [sp], #112",
        "ret",
        hook = sym yield_hook,
    );
}

#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
unsafe extern "C" fn probe_regs(regs: *mut [u64; NREGS]) {
    naked_asm!(
        "push   rbp",
        "push   rbx",
        "push   r12",
        "push   r13",
        "push   r14",
        "push   r15",
        "push   rdi",
        "mov    rbx, [rdi]",
        "mov    rbp, [rdi + 8]",
        "mov    r12, [rdi + 16]",
        "mov    r13, [rdi + 24]",
        "mov    r14, [rdi + 32]",
        "mov    r15, [rdi + 40]",
        "call   {hook}",
        "pop    rdi",
        "mov    [rdi], rbx",
        "mov    [rdi + 8], rbp",
        "mov    [rdi + 16], r12",
        "mov    [rdi + 24], r13",
        "mov    [rdi + 32], r14",
        "mov    [rdi + 40], r15",
        "pop    r15",
        "pop    r14",
        "pop    r13",
        "pop    r12",
        "pop    rbx",
        "pop    rbp",
        "ret",
        hook = sym yield_hook,
    );
}

#[test]
fn callee_saved_registers_preserved() {
    let handles: Vec<_> = (1..4u64)
        .map(|id| {
            spawn(move || {
                let want: [u64; NREGS] =
                    std::array::from_fn(|i| (id << 32) | i as u64);
                let mut regs = want;
                unsafe { probe_regs(&mut regs) };
                assert_eq!(regs, want);
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
}

/// Same as `probe_regs`, but for the FP callee-saved registers d8-d15.
/// System V x86_64 has no such registers.
#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
unsafe extern "C" fn probe_fp_regs(regs: *mut [u64; 8]) {
    naked_asm!(
        "stp    x29, x30, [sp, #-96]!",
        "stp    d8, d9, [sp, #16]",
        "stp    d10, d11, [sp, #32]",
        "stp    d12, d13, [sp, #48]",
        "stp    d14, d15, [sp, #64]",
        "str    x0, [sp, #80]",
        "ldp    d8, d9, [x0]",
        "ldp    d10, d11, [x0, #16]",
        "ldp    d12, d13, [x0, #32]",
        "ldp    d14, d15, [x0, #48]",
        "bl     {hook}",
        "ldr    x9, [sp, #80]",
        "stp    d8, d9, [x9]",
        "stp    d10, d11, [x9, #16]",
        "stp    d12, d13, [x9, #32]",
        "stp    d14, d15, [x9, #48]",
        "ldp    d8, d9, [sp, #16]",
        "ldp    d10, d11, [sp, #32]",
        "ldp    d12, d13, [sp, #48]",
        "ldp    d14, d15, [sp, #64]",
        "ldp    x29, x30, [sp], #96",
        "ret",
        hook = sym yield_hook,
    );
}

#[cfg(target_arch = "aarch64")]
#[test]
fn callee_saved_fp_registers_preserved() {
    let handles: Vec<_> = (1..4u64)
        .map(|id| {
            spawn(move || {
                let want: [u64; 8] =
                    std::array::from_fn(|i| (id << 32) | i as u64);
                let mut regs = want;
                unsafe { probe_fp_regs(&mut regs) };
                regs == want
            })
        })
        .collect();
    let ok: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(ok, [true; 3]);
}
