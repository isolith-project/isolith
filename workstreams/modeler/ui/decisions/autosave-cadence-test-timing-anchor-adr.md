---
title: Autosave Cadence Test Timing Anchor (app-clock vs harness stopwatch)
decision: autosave_cadence_test_asserts_app_observed_cadence_not_harness_stopwatch
version: 1.0.0
date: 2026-12-08
status: Ratified
owner: Isolith program governance / modeler UI workstream (wave 0 follow-up)
applies_to: crates/oep-app/src/autosave.rs, crates/oep-app/tests/prefs.rs, the macOS preview lane (.github/workflows/macos-preview.yaml) and any future test that measures a real elapsed-time relationship in the shipped editor
supersedes: the short-cadence leg assertion in `autosave_cadence_preference_changes_actual_timing` as landed at 5181951 / the UI-H4 wave
---

# Autosave Cadence Test Timing Anchor

The macOS preview lane (`macos-preview.yaml`, a required check) flaked
intermittently on `autosave_cadence_preference_changes_actual_timing`
(`crates/oep-app/tests/prefs.rs`). This record states the root cause, the fix,
and why the old anchor was load-sensitive only on Apple-silicon runners.

## 1. Symptom (measured, captured 2026-12-08 from run 48021449401 attempt 1)

```
test autosave_cadence_preference_changes_actual_timing ... FAILED
thread '...' panicked at crates/oep-app/tests/prefs.rs:395:5:
short-cadence write landed in [911 ms]; expected ~1.6 s
test result: FAILED. 205 passed; 1 failed; ... finished in 17.81s
```

The failing assertion is the lower floor of the short-cadence window. The
configured cadence is **1600 ms**; the test measured **911 ms**. The write did
not land early — the *measurement* under-counted the cadence.

## 2. Root cause (why the old assertion was load-sensitive)

`run_cadence_and_time` (crates/oep-app/tests/prefs.rs) did:

1. Build the harness, then `h.run(); h.step();` to get the app initialized.
2. Capture `start = Instant::now()`.
3. Seed a dirty doc, then poll `autosave_report(&h)` until the write lands,
   measuring `start.elapsed()`.

But the autosave layer arms its timer **on the first show frame** — during the
warm-up frames in step 1, *before* the stopwatch in step 2:

```rust
let start = Instant::now();       // step 2: after warm-up frames
...
// autosave::init, on first show frame (step 1):
st.next_due_ms = now_ms() + interval_ms();   // armed here, not at start
```

So the measured window is `(write_time) - (start)` = `(arm_time + interval) -
(start) = interval - (start - arm_time)`. The term `(start - arm_time)` is the
wall time spent in the harness warm-up frames (wgpu/Metal first-frame init plus
kittest stepping). On a fast, idle runner that term is tiny and measured is
~1600 ms. On the shared Apple-silicon lane under load the warm-up reached
~689 ms, so measured fell to 911 ms — **below the 1000 ms floor**.

Why only Apple silicon / not ubuntu: the ubuntu gate runs the same test but its
harness warm-up (software Vulkan adapter, lower runner contention) is small and
consistent, so `(start - arm_time)` stays near zero and measured ≈ interval.
The Apple-silicon lane drives a real Metal adapter on a shared, load-variable
runner where first-frame cost is both large and jittery — the observed 689 ms
is for one bad run, and the amount subtracted varies run to run, which is the
*intermittent* part.

The floor is deliberate: UI-H4's falsification (`falsification.txt`) requires a
wiring regression (a ~1 s clamp) to land measurably below the honest 1.6 s
cadence write, so the floor could not simply be dropped or lowered without
resurrecting the falsification gap.

## 3. Decided fix

Measure the cadence in **the app's own clock**, not a test-side stopwatch that
starts after load-variable warm-up:

- `autosave.rs`: `AutosaveState` now records `armed_at_ms` (the `now_ms()` split
  when `next_due_ms` was armed, i.e. the real arm instant) and
  `last_cadence_ms`, set on each cadence write as
  `now_ms().saturating_sub(armed_at_ms)`. Both endpoints come from the app's
  `SystemTime` clock. The UI-G3 report oracle publishes
  `cadence_observed_ms=<last_cadence_ms>`.
- `prefs.rs`: the short-cadence leg asserts
  `(1_200..=8_000).contains(cadence_observed_ms)` instead of the harness
  stopwatch elapsed. Because the app only writes once `now_ms() >= armed_at +
  interval`, the app-observed cadence is **structurally >= the interval**
  (here >= 1600 ms) on any host, under any load — the warm-up frames are
  between `armed_at_ms` and the write, and both are read from the app's clock,
  so nothing can subtract them from the measurement.

Why this preserves the falsification: a broken ~1 s cadence clamp yields an
app-observed cadence of ~1000 ms, which is below the 1200 floor; the honest
1.6 s cadence yields >= 1600 ms, safely inside. The upper bound (8000 ms)
absorbs the frame-step overshoot that host load can add *above* the interval.

## 4. Options weighed and rejected

- **Loose multiple window on the harness stopwatch** (e.g. `500..=8000`):
  simply widening the old window does not remove the mechanism — the warm-up
  that is subtracted is unbounded under contention, and crowding the floor
  toward 0 either re-opens the falsification gap or stays flaky.
- **Fake/injected clock in the production cadence path**: heavier surface in
  shipped code for a test-only need; the app-observed anchor already makes the
  measurement deterministic with a two-field, read-only addition to the oracle.
- **`--test-threads` / serialising the leg**: treats the symptom on one lane,
  does not fix the measurement, and would slow every PR.

## 5. Coverage boundary

Verified by `cargo test -p oep-app --tests` on the Apple-silicon lane across
repeated runs (see the CI-FLAKE-MACOS-AUTOSAVE-TIMING card thread). The
long-cadence leg was already load-robust (12 s interval vs a ~1.7 s
not-yet-window and a 20 s cap) and is unchanged. The updated printout still
quotes the harness-side elapsed for continuity (`short_fired_after_ms`) plus
the new app-observed evidence (`short_observed_cadence_ms`) that is now the
accepted measurement.

## 6. Fast-lane fixes required by this PR (pre-existing, unrelated to the timing flake)

Landing a fix in the timed crate made this the first PR that touches
`crates/oep-app` *only* (every prior oep-app PR also touched `scripts/`, which
forces the contrib fast lane's `TOUCHED=ALL` fallback and hides two latent
scoping gaps). Both are real and were blocking the required linux checks, so
they are repaired in the same PR:

- **`unit` leg (`--lib`) on a binary-only crate.** `oep-app` has no `[lib]`
  target (`[[bin]]` only), so a scoped `cargo test -p oep-app --lib` failed
  with "no library targets found in package oep-app" before running anything.
  The leg now passes `--lib` only to touched crates that declare a `[lib]`;
  binary-only members have no lib unit tests (their acceptance tests live
  under `crates/oep-app/tests/` and run in the `integration` leg).
- **`integration` leg missing the `oep-pdm` runtime binary.** The editor
  suite's autosave/vault tests spawn a real `oep-pdm` (tests/autosave.rs
  panics otherwise). The `ALL` path builds it via `--workspace`; the scoped
  path built only the touched crate, so `cargo test -p oep-app --tests`
  failed 5 tests at "oep-pdm binary not found". The scoped leg now opts
  `oep-pdm` in explicitly when `oep-app` is touched (same resolution the
  macOS preview lane already used, measured 2026-12-07).

