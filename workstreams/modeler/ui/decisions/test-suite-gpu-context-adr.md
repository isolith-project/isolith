---
title: Isolith Test-Suite GPU Context Decision (single wgpu context per test process)
decision: single_wgpu_context_per_test_process_for_kittest_app_suites
version: 1.0.0
date: 2026-12-07
status: Ratified
owner: Isolith program governance / modeler UI workstream (wave 0)
applies_to: every `cargo test --workspace` leg (local and CI), the kittest app suites under `crates/oep-app/tests/`, and any future test that drives the real `app::App` or acquires a wgpu context
supersedes: nothing (first decision record for the test-suite GPU lifecycle; the UI-H0A proof `workstreams/modeler/ui/proof/UI-H0A/PROOF.md` is the measured evidence this record distills)
---

# Isolith Test-Suite GPU Context Decision

A full `cargo test --workspace` can crash with SIGSEGV **at process exit,
after every test in a suite has reported ok** - a first-time contributor's run
looks like a broken product. This record states the cause, the fix (already
implemented and merged as the UI-H0A card), and the options that were weighed
and rejected, so the next person who sees a teardown SIGSEGV fixes it the same
way instead of re-deriving it.

## 1. Cause (measured, recorded in `proof/UI-H0A/PROOF.md`)

The crash is a thread-safety race in the Vulkan loader's ICD-library lifecycle,
not a defect in product code:

1. Every kittest app binary runs its tests on one libtest thread per core
   (20 on U1). Each test builds a real `app::App` through
   `Harness::build_eframe`; the viewport panel then calls
   `select_backend -> device::acquire()`.
2. `register_egui_device` was only ever called from `main.rs` (the real
   binary). No test binary registered an egui device, so **every** `acquire()`
   fell to `autonomous()` and fabricated a fresh `wgpu::Instance`/`Adapter`/
   `Device`/`Queue` per acquisition.
3. Dozens of contexts created and destroyed concurrently (one per test, N
   threads) race the loader. gdb caught the exact crash: one thread executing
   inside `libvulkan.so.1` (frames resolved as `??` - the mapping torn down)
   while another thread runs `vkEnumeratePhysicalDevices -> dlclose ->
   _dl_close_worker`, unmapping an ICD library the first thread is mid-call
   inside (see the gdb stack in PROOF.md: `set_debug_utils_object_name` /
   `create_buffer` on thread A, `_dl_close` on thread B).

Controlled reproduction on U1 (`layout` binary, pre-fix):

| Configuration | Result |
|---|---|
| `--test-threads=1` | 5/5 clean (serialized creation) |
| `--test-threads=20` | 3/5 clean (2/5 SIGSEGV, signal 11) |
| `ISOLITH_GPU=off` (no wgpu context) | 6/6 clean |

Singleton and serialized runs pass; the crash needs a wgpu context **and**
concurrent test threads creating their own devices. Production is safe because
`main.rs` registers ONE egui device and every backend shares it - the test
harness violated that invariant by letting every test make its own context.

## 2. Decision: single wgpu context per test process

ADOPT the **single-wgpu-context-per-process rule** for every test suite that
drives the real app or acquires a GPU device: exactly one
`Instance`/`Adapter`/`Device`/`Queue` is created per test binary, it is kept
alive for the process lifetime, and it is registered as the shared egui device
so every later acquisition returns that same context.

Implementation (merged as UI-H0A, `crates/oep-app/tests/common/mod.rs`):

- On first use, `ensure_shared_ctx()` calls `device::acquire()` exactly once,
  keeps the owning context alive in a process-wide `OnceLock<Mutex<Option<_>>>`
  (never dropped mid-process), and registers its device+queue as the shared
  egui device via `device::register_egui_device`.
- Every suite's harness calls `common::ctx()` (or `ctx_expect()`) before the
  first frame, so the one context exists and is registered before any
  `select_backend` runs. The two direct-acquisition call sites
  (`gpu_shading`, `pick_gpu`) route through it too.
- This mirrors the production model byte-for-byte: `main.rs` registers ONE
  egui device and everyone shares it. A test is not weakened - it stops
  fabricating a context per test and uses the same context shape the shipped
  binary uses.
- The `oep-viewer` GPU integration suites (which cannot share the app's
  harness) keep their existing process-wide `gpu_lock()` serialization, the
  documented "lavapipe segfaults on concurrent device create/destroy in one
  process" guard; the app suites now need no lock because there is one context.

Why this shape: it removes the race at the source (the same code that is safe
in production is safe in tests), costs one context per test binary regardless
of test count or thread count, and changes no test's assertions.

## 3. Options weighed and rejected

| Option | Why rejected |
|---|---|
| Serialize device creation in the app suites with a process-wide `gpu_lock()` (the oep-viewer pattern) | Works, but keeps the per-test-context destruction path alive and serializes tests that need not be serialized; the single-context rule is strictly less machinery and matches production |
| Set `ISOLITH_GPU=off` in the test leg (or in CI) | Hides the GPU viewport path from every test run; a real regression in the GPU backend would pass green. Only used as a *diagnostic control*, never as the fix |
| Force `--test-threads=1` (serialize the whole leg) | A workaround developers/CI would have to remember; single-threaded runs hide exactly the concurrency the suite is meant to exercise |
| Hold the Vulkan loader open for the process lifetime from test code | The loader is an implementation detail of wgpu's `Instance`; keeping the `Instance` (as this fix does) achieves the same effect through wgpu's own ownership, with nothing pinned by hand |
| Retry loop / gate tolerance (re-run a crashed leg) | Hides the defect instead of removing it; a new contributor hits the raw crash on their first run |
| Removing or weakening the layout/GPU tests | Out of scope by card; the tests are the acceptance evidence |

## 4. Evidence

- `workstreams/modeler/ui/proof/UI-H0A/PROOF.md`: gdb mechanism, controlled
  reproduction, post-fix 12-run measure (12 consecutive `cargo test
  --workspace` runs, 99,180 passed / 0 failed / 0 SIGSEGV), six-leg gate green.
- This card's independent re-verification walk (card t_00a0de1f): five
  consecutive `cargo test --workspace -j 4` runs on U1 with `ISOLITH_GPU`
  unset, all green; full-suite wall-clock before and after reported in the card
  metadata; CI installs `mesa-vulkan-drivers` (lavapipe) and runs the same
  `--workspace` test paths with no environment variables - the same path a
  fresh-clone contributor runs.
- The fix ships in `main` (UI-H0A, commit 7d3d5c7); no gate script, no CI
  workaround, no test tolerance was added.

## Change log

- 1.0.0 (2026-12-07): ratified at wave 0 with the DEV-FIRST-TEST card's
  five-run verification.
