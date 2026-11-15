#[cfg(target_arch = "aarch64")]
mod arm64;
#[cfg(target_arch = "aarch64")]
pub use arm64::*;

#[cfg(target_arch = "x86_64")]
mod x86_64;
#[cfg(target_arch = "x86_64")]
pub use x86_64::*;

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("Unsupported architecture");

/// Switch context `from` to `to`.
///
/// SAFETY (crate-internal contract):
pub(super) fn context_switch(from: *mut Context, to: *const Context) {
    unsafe { switch_to(from, to) };
}
