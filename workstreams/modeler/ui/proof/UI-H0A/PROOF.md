# UI-H0A GATE-FIX-KITTEST-TEARDOWN: make the workspace test leg deterministic

Card: make the six-leg gate's workspace leg deterministic. The leg had been
dying at exit with SIGSEGV for the whole program: UI-G1 needed a -j1 rerun,
UI-G2 needed 3 attempts, UI-G3 needed 4, UI-G4 needed 5. Every crash had the
same signature: the suites reported clean and the process then died at exit
with SIGSEGV in the egui_kittest teardown. The fix is a single-wgpu-context-per-
process rule in the kittest app suites, matching the model `main.rs` already
uses in production.

## STEP 0

From the worktree:

```
git fetch github
git merge github/wave/ui-h
```

The branch `ui/h0a-gate-fix-kittest` was created from `github/wave/ui-h` and
already contains the wave head (a5bcf4a, wave-G checkpoint). The merge
brings nothing: `git rev-parse HEAD` equals `git rev-parse github/wave/ui-h`
== a5bcf4a, and `git log github/wave/ui-h..HEAD` is empty. Nothing to merge;
no rebase, no reset.

## Mechanism (measured, not guessed)

### Reproduction

The gate leg is `cargo test --workspace` (see `scripts/gate/precommit-gate.sh`
and the wave-close transcripts). Reproduced locally at the wave head:

```
$ cargo test --workspace -j 4      # first attempt
test result: ok. 184 passed; ...   # layout reported clean...
error: test failed, to rerun pass `-p oep-app --test layout`
  process didn't exit successfully: .../layout-2b8cb71f27caa7ec (signal: 11, SIGSEGV)
```

So the suite binary reports every test ok and then the process dies with
SIGSEGV at exit. This is the egui_kittest teardown crash the wave-G cards
chased with retries.

Targeted reproduction with the `layout` binary (184 tests) direct:

```
--test-threads=1   : 5/5 clean
--test-threads=20  : 3/5 clean  (2/5 SIGSEGV, signal 11)
ISOLITH_GPU=off    : 6/6 clean  (no wgpu context created at all)
```

So the crash needs (a) a wgpu context and (b) concurrent test threads. Each
test thread creating its own device is the trigger.

### Root cause

1. Every kittest app binary runs its tests on N libtest threads (default one
   per core, 20 here). Each test builds a real `app::App` through
   `Harness::build_eframe`, and the viewport panel then calls
   `select_backend -> device::acquire()`.
2. `register_egui_device` is only ever called from `main.rs` (the real
   binary). No test binary registers an egui device, so every `acquire()`
   falls to `autonomous()` and fabricates a FRESH `wgpu::Instance`/
   `Adapter`/`Device`/`Queue` per acquisition.
3. Dozens of contexts being created and destroyed concurrently (one per test,
   N threads) races the Vulkan loader's ICD-library lifecycle. gdb catches
   the exact crash: one thread executing inside `libvulkan.so.1` (frames
   resolved as `??`, meaning the mapping was torn down) while another thread
   runs `vkEnumeratePhysicalDevices -> dlclose -> _dl_close_worker`. The
   dlclose unmaps an ICD library another thread is mid-call inside.

Quoted from the gdb transcript on this host (union of the two crash captures):

```
Thread 179 "five_regions_re"  _dl_close_worker (map=..., force=false) at ./elf/dl-close.c:741
Thread 181 "region_geometry"  0x... in ?? () from /lib/aarch64-linux-gnu/libvulkan.so.1
crash stack (thread 181):
  #0  0x... in ?? () from /lib/aarch64-linux-gnu/libvulkan.so.1
  #1  0x... in ?? () from /lib/aarch64-linux-gnu/libvulkan.so.1
  #2  0x... in ?? () from /lib/aarch64-linux-gnu/libvulkan.so.1
  #3  ash::ext...::debug_utils::Device::set_debug_utils_object_name (ash-0.38.0)
  #4  wgpu_hal::vulkan::DeviceShared::set_object_name (wgpu-hal-30.0.2)
  #5  wgpu_hal::vulkan::device::create_buffer (wgpu-hal-30.0.2)
  ... GpuBackend::new -> init_pipeline -> create_buffer (oep-viewer/src/gpu/mod.rs:1425)
Thread 179 stack (the unloader):
  #0  _dl_close_worker (dl-close.c:741)
  #1  _dl_close
  #6  vkEnumeratePhysicalDevices () from /lib/aarch64-linux-gnu/libvulkan.so.1
```

The `??` frames in the crashing thread are the unmapped tail of a library the
other thread's dlclose just freed. This is a concurrency race on the Vulkan
loader's handling of per-process device/create-destroy, not a fault in our
product code: in production `main.rs` registers ONE egui device and every
backend shares it, so real runs never create more than one context per
process. The test harness violated that invariant by letting every test make
its own.

The oep-viewer GPU suites already guard this same class with a process-wide
`gpu_lock()` mutex, whose comment names it explicitly: "The lavapipe software
ICD segfaults when multiple tests create/destroy devices concurrently in one
process." The app suites had no such guard.

## Fix

Preferred shape from the card: a single-wgpu-context-per-process rule. New
support module `crates/oep-app/tests/common/mod.rs`:

- On first use, call `device::acquire()` once (creating one Instance/Adapter/
  Device/Queue if an adapter is reachable), keep the owning context alive in a
  process-wide `OnceLock`, and register its device+queue as the shared egui
  device via `device::register_egui_device`.
- Afterwards every `device::acquire()` returns that same context, exactly the
  production single-GPU-runtime model.
- `common::ctx()` / `ctx_expect()` are the suite-facing entry points.

Every kittest suite that drives the real app now calls `common::ctx()` before
its first frame, so the one context exists (and is registered) before any
`select_backend` runs. The two direct-acquisition call sites
(`gpu_shading::gpu_backend`, `pick_gpu` id-buffer oracle) route through
`common::ctx()/ctx_expect()` too.

Affected files (owned): `tests/common/mod.rs` (new), and the build_eframe
harness builder in all 32 test suites under `crates/oep-app/tests/` plus the
two direct-acquire call sites. No product source changed; no gate script
changed; no test weakened, skipped, ignored or deleted; no retry wrapper; no
gate tolerance added.

## Verification (controlled)

Before: `layout` binary at --test-threads=20 crashed 2/5. After the fix:

```
layout       5/5 clean  (--test-threads=20)
nav_cube     5/5 clean  (that binary crashed in UI-G4 attempt 1)
pick_gpu     5/5 clean  (crashed in UI-G2 attempt 2, UI-G3 attempt 3)
feature_tree 5/5 clean  (crashed in UI-G2 attempt 1)
measure      5/5 clean
gpu_shading  5/5 clean
```

Serial remains 3/3 clean. DONE measure: 12 consecutive `cargo test
--workspace` runs, one attempt each,
transcripts `transcripts/ws-runs/run-*.txt`. Every run: **0 failed, 0 SIGSEGV,
8265 passed**. Ten of the twelve are the consecutive default-parallelism block
(`run-1-default`...`run-10-j1`), of which three use `-j 1` (the setting that
flaked most in G3 and G4); then explicit `-j 4` and `-j 1` runs. The runner
(`run_ws_measure.sh`) stops on the first non-clean run; it completed.

Aggregate across the 12 runs: **99180 passed / 0 failed / 0 SIGSEGV**.

## Six-leg gate (once, on the committed head 35904a3)

Transcripts `transcripts/gate/`:

| Leg | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS (0) - `01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) - `02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 238 suites / 8265 passed / 0 failed / 0 SIGSEGV - `03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - `04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green - `05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `2c51ab37...` byte-identical, no drift - `06-shot.txt` |

No gate script changed (the card's "only if required"); the fix is entirely in
the owned test files.

## Self-check

- No test weakened/skipped/ignored/deleted: the diff only adds the ctx
  registration before existing harness builds and reroutes two acquisition
  sites; test bodies and assertions untouched.
- No gate tolerance: `scripts/gate/precommit-gate.sh` and `scripts/ci_local.sh`
  unchanged.
- No retry loop: `run_ws_measure.sh` runs each leg once and stops on the
  first non-clean run.
- The flake-verification logic committed in UI-G4's proof still passes: G4
  verified `layout` (184 passed) and `measure` (193 passed) green in isolation
  "on the same checkpoint head". Both are green in every one of the 12
  workspace runs here (the workspace aggregate includes them), and the crash
  that required the -j1/-j4 reruns is gone: `layout` and `measure` each ran
  5/5 clean at --test-threads=20 after the fix.
- `target/` deleted before completion (`du -sh` showed 50G, removed, disk 75%).

## Landing

See the branch history: `git push github HEAD`, no-ff merge onto
`github/wave/ui-h`, push, landing record, DCO sign-off on every commit.
