# UI-H0A landing record

Card: UI-H0A GATE-FIX-KITTEST-TEARDOWN. Feature branch `ui/h0a-gate-fix-kittest`
landed onto `github/wave/ui-h` with a no-ff merge. Main untouched.

- Feature branch tip: `31d158e` (proof commit), pushed to github, remote
  read-back `31d158ed020e2d778d56f6c668addc529c7f0714`.
- Wave head before merge: `a5bcf4a` (`github/wave/ui-h`).
- No-ff merge onto the wave: `33c7c4b` (merge-UI-H0A).
- `wave/ui-h` pushed to github: remote read-back `33c7c4b6aea35c487c8f6b9af3112fbb1eab2349`
  equals local HEAD `33c7c4b...` (verified).
- Feature branch is an ancestor of the merge: not by ancestry (the merge is
  no-ff, the feature is the second parent), but the merge's second parent is
  exactly `31d158e`, so every feature commit rides the wave.

## What landed

The workspace test leg of the six-leg gate was dying at exit with SIGSEGV (the
documented egui_kittest teardown flake, waves G1..G4). Root cause measured:
every kittest app binary runs tests on N threads, and because
`register_egui_device` is only called in `main.rs`, every test's viewport
`acquire()` made a fresh wgpu Instance/Adapter/Device/Queue, racing the Vulkan
loader's ICD dlclose (gdb: one thread inside libvulkan.so.1 while another runs
`vkEnumeratePhysicalDevices -> dlclose`). Fix: a single wgpu context per
process in the kittest suites, mirroring main.rs. 12 consecutive
`cargo test --workspace` runs clean (99180 passed / 0 failed / 0 SIGSEGV), and
the six-leg gate on the committed head `35904a3` is green on all six legs.

See `workstreams/modeler/ui/proof/UI-H0A/PROOF.md` for the mechanism, evidence
and the full measured runs.
