# cord

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Rust Edition 2024](https://img.shields.io/badge/edition-2024-orange.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/)
[![Zero Dependencies](https://img.shields.io/badge/dependencies-0-brightgreen.svg)](#)
[![Status: Experimental PoC](https://img.shields.io/badge/status-experimental%20PoC-yellow.svg)](#status--limitations)

**Cooperative, stackful fibers from scratch in pure Rust and `naked_asm!`.**
No `async`/`await`. No `Pin` or `Future` state machines. No external crates.

> Yield from *anywhere* in the call stack — even inside deep recursion — with a single `cord::task::yields()`.

---

## Why `cord`?

Most async runtimes in Rust use **stackless** coroutines (`async`/`await`), where suspension points must propagate all the way up the call signature.

`cord` explores the other side of the design space: **stackful user-space fibers**. Each task gets its own heap-allocated stack and swaps CPU callee-saved registers directly in inline assembly, letting ordinary synchronous functions pause and resume mid-execution.

---

## Quick Start

Add `cord` via Git in your `Cargo.toml`:

```toml
[dependencies]
cord = { git = "https://github.com/<user>/cord" }
```

```rust
fn deep_work(id: u32, depth: u32) -> u32 {
    if depth == 0 {
        // Suspend right here in the middle of a normal call stack
        cord::task::yields();
        return id;
    }
    deep_work(id, depth - 1) + 1
}

fn main() {
    let h1 = cord::task::spawn(|| deep_work(10, 5));
    let h2 = cord::task::spawn_with_stack(32 * 1024, || deep_work(20, 5));

    // Drive the thread-local FIFO scheduler until all tasks finish
    cord::sched::run();

    assert_eq!(h1.join().unwrap(), 15);
    assert_eq!(h2.join().unwrap(), 25);
}
```

---

## Architecture Support

| Target | ABI | Status | Details |
|---|---|---|---|
| `x86_64` | System V | **Tested** | Saves `rbp`, `rbx`, `r12`–`r15`; 16-byte stack alignment (`rsp % 16 == 8` on entry) |
| `aarch64` | AAPCS64 | **Unverified** | Saves `x19`–`x30` (`stp`/`ldp`); implemented, pending hardware/QEMU test |
| Others | — | **Compile Error** | Explicitly rejected via `compile_error!` |

---

## Status & Limitations

`cord` is an **experimental proof of concept** built for learning and exploring low-level runtime internals. Keep these caveats in mind:

- **No guard pages**: Stack overflows are not caught and will corrupt adjacent heap memory.
- **Cooperative scheduling**: A task that never calls `cord::task::yields()` will starve other tasks.
- **Single-threaded**: The scheduler is `thread_local!`; `JoinHandle<T>` is `!Send`.
- **Unwind required**: Panic containment relies on `catch_unwind` and will not catch panics under `panic = "abort"`.
- **Integer registers only**: `switch_to` does not preserve floating-point/SIMD control registers (`mxcsr`, x87 CW, `fpcr`).
- **`yields()` invariant**: Calling `cord::task::yields()` outside a running task will panic.

## Roadmap

- [x] `x86_64` support
- [x] `aarch64` support
- [x] Configurable stack size with minimum clamp & 16-byte alignment
- [x] `JoinHandle<T>` (`join`, `try_join`) & `catch_unwind` panic isolation
- [x] Integration tests (`tests/scheduler.rs`)
- [ ] Verify `aarch64` on hardware or QEMU CI
- [ ] Guard pages via `mmap` + `mprotect` (`PROT_NONE`)
- [ ] Inline assembly probe tests for callee-saved register preservation

---

## Testing

```bash
cargo test
cargo test --release
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
