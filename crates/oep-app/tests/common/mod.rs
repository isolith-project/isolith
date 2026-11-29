//! UI-H0A GATE-FIX-KITTEST-TEARDOWN: one wgpu context per test process.
//!
//! The six-leg gate's workspace leg has been dying at exit with SIGSEGV for the
//! whole program (UI-G1..UI-G4 needed retries; the suites reported clean and
//! the process then crashed). The mechanism, measured on this host:
//!
//! 1. Every kittest app binary runs its tests on N libtest threads (default:
//!    one per core). Each test builds a real `app::App` through
//!    `Harness::build_eframe`, and the viewport panel then calls
//!    `select_backend -> device::acquire()`.
//! 2. `register_egui_device` is only ever called from `main.rs` (the real
//!    binary). No test binary registers an egui device, so every `acquire()`
//!    falls to `autonomous()` and fabricates a FRESH
//!    `wgpu::Instance`/`Adapter`/`Device`/`Queue` per acquisition.
//! 3. Dozens of contexts being created and destroyed concurrently (one per
//!    test, N threads) races the Vulkan loader's ICD-library lifecycle. gdb
//!    catches the exact crash: one thread executing inside `libvulkan.so.1`
//!    (frames resolved as `??` = the mapping was just torn down) while another
//!    thread runs `vkEnumeratePhysicalDevices -> dlclose -> _dl_close_worker`.
//!    The dlclose unmaps an ICD library another thread is mid-call inside.
//!
//! Controlled reproduction on this host (binary `layout`, 184 tests):
//!   --test-threads=1  : 5/5 clean
//!   --test-threads=20 : 3/5 clean (2/5 SIGSEGV, signal 11)
//!   ISOLITH_GPU=off   : 6/6 clean (no wgpu context at all)
//!
//! The oep-viewer GPU suites already guard the same class with a process-wide
//! `gpu_lock()` ("lavapipe segfaults on concurrent device create/destroy in
//! one process"). The app suites had no such guard.
//!
//! THE FIX (preferred shape: a single-wgpu-context-per-process rule). Real
//! runs are safe because `main.rs` registers ONE egui device and every backend
//! shares it, exactly one GPU context per process. This module mirrors that for
//! the kittest harness: the first test to need a GPU context creates ONE
//! context, keeps it alive for the whole process, and registers it as the
//! shared egui device (the production single-context model), so every
//! subsequent `acquire()` returns that same
//! context. No test is weakened; it only stops fabricating one context per
//! test, matching the production model. Call `ensure_shared_ctx()` (or use
//! `ctx()`) before any GPU-touching path in each suite.

use oep_viewer::gpu::device::{self, GpuContext};
use std::sync::{Mutex, OnceLock};

/// The one process-wide context every suite shares.
static SHARED: OnceLock<Mutex<Option<GpuContext>>> = OnceLock::new();

/// Create the single process-wide context on first use and register it as the
/// shared egui device, so every later [`device::acquire`] returns it (the
/// production single-GPU-runtime model: `main.rs` does exactly this).
/// Idempotent and thread-safe: only one context is ever created, and any
/// thread that races the first creation blocks until it is registered.
fn ensure_shared_ctx() {
    let slot = SHARED.get_or_init(|| Mutex::new(None));
    let mut guard = slot.lock().expect("shared gpu ctx lock");
    if guard.is_none() {
        if let Some(ctx) = device::acquire() {
            // Register device+queue so every later acquire() returns THIS
            // context; keep the owning context (with its Instance) alive in a
            // stable place so the wgpu Instance is never dropped mid-process.
            device::register_egui_device(ctx.device.clone(), ctx.queue.clone());
            *guard = Some(ctx);
        }
    }
}

/// The shared context for any suite that drives the real app's GPU viewport
/// (or any other wgpu path). Returns the same device/queue for the whole
/// process, created at most once.
pub fn ctx() -> Option<GpuContext> {
    ensure_shared_ctx();
    device::acquire()
}

/// Equivalent to [`ctx`] with the expect, for direct-acquisition call sites.
pub fn ctx_expect() -> GpuContext {
    ctx().expect("GPU context (adapter reachable on this host)")
}
