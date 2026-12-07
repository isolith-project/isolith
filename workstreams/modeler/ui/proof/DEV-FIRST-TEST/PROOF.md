# DEV-FIRST-TEST: a fresh clone's `cargo test --workspace` passes with no hand-set env vars

Card t_00a0de1f. A new contributor's first `cargo test --workspace -j 4` after a
fresh clone used to look like a broken product: the run could die with SIGSEGV
at process exit *after every test reported ok*. The `oep-app` layout suite was
the named crash site. This record proves the fix (already in `main` as UI-H0A,
commit 7d3d5c7) holds from a fresh-tree run with `ISOLITH_GPU` unset, and
records the before/after wall-clock the card asks for.

## Root cause (from `workstreams/modeler/ui/proof/UI-H0A/PROOF.md` and re-proven here)

Thread-safety race in the Vulkan loader's ICD-library lifecycle: with every
kittest test thread fabricating its OWN fresh `wgpu::Instance` -> `dlclose`
cycle, one thread can be mid-call inside `libvulkan.so.1` when another thread's
`vkEnumeratePhysicalDevices` -> `dlclose` unmaps the library. Fix: one shared
wgpu context per test process, held alive for the process lifetime
(`crates/oep-app/tests/common/mod.rs`), mirroring the production
single-GPU-runtime model in `main.rs`. The `oep-viewer` GPU integration suites
keep their process-wide `gpu_lock()` serialization. No test weakened, no gate
script changed.

## Before (pre-fix, tree a5bcf4a, `ISOLITH_GPU` unset)

The pre-fix tree is non-deterministic:

- `cargo test --workspace -j 4`: did not complete reliably on this host - test
  binaries stalled near-idle and the leg hung (killed after >50 min, 13 suite
  results). This hang is itself part of the pathological
  many-contexts-per-process behaviour.
- Direct `layout` binary at `--test-threads=20` (the PROOF reproduction), 3
  tries: `run1` ok (4.43 s), `run2` **SIGSEGV - Command terminated by signal 11,
  core dumped** (2.87 s) with all tests reporting ok first (`01-before-fix-layout-sigsegv.txt`),
  `run3` hung past 60 s in the tiling tests (`02-before-fix-layout-hang.txt`).

No stable full-suite wall-clock exists before the fix: the leg crashes or hangs.

## After (fix in tree, `ISOLITH_GPU` unset)

Five consecutive `cargo test --workspace -j 4` runs on U1, one attempt each,
no env vars. All green, exit 0, 245 suites / 10,081 passed / 0 failed per run:
`03-after-run1.log` (representative transcript).

| Run | Wall-clock | Result |
|---|---|---|
| 1 | 277.10 s | exit 0, 245 suites / 10,081 passed / 0 failed |
| 2 | 279.80 s | exit 0, identical |
| 3 | 282.01 s | exit 0, identical |
| 4 | 278.78 s | exit 0, identical |
| 5 | 279.22 s | exit 0, identical |

Aggregate: 5 runs, 1,225 suite-results, **50,405 passed / 0 failed / 0
SIGSEGV**. The `layout`, `pick_gpu`, `gpu_shading` binaries were additionally
stress-run 15x / 8x / 8x at `--test-threads=20`, all clean.

## CI runs the same path

`.github/workflows/ci.yaml` installs `mesa-vulkan-drivers` (lavapipe) and runs
`cargo test --workspace --lib` and `cargo test --workspace --tests` with no
environment variables - the exact path a fresh clone runs. `scripts/gate/*`
and the precommit gate use plain `cargo test`; nothing sets `ISOLITH_GPU`,
`--test-threads`, or a retry wrapper. The fix ships in the tree, not in a
developer-known workaround.

## Decision record

`workstreams/modeler/ui/decisions/test-suite-gpu-context-adr.md` (1.0.0)
records the cause, the chosen single-context fix, and the rejected options
(serial lock, `ISOLITH_GPU=off`, `--test-threads=1`, manual loader pin, retry
loop, removing tests).

## Transcripts

- `01-before-fix-layout-sigsegv.txt` - pre-fix layout SIGSEGV (signal 11, core)
- `02-before-fix-layout-hang.txt` - pre-fix layout hang
- `03-after-run1.log` - representative post-fix full-workspace run (245/245 green)
