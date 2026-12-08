# DIST-MACOS measurement evidence — 2026-12-07

Measured on the U1/GB-10 class build host (aarch64 Linux, rustc 1.98.1, the
same toolchain the release lane builds on). These commands back the claims in
`workstreams/release-engineering/packaging/macos-build-decision.md`.

## 1. Editor source has no platform-specific code

```
$ grep -rn "target_os\|darwin\|macos\|apple\|objc\|appkit" crates/oep-app/src crates/oep-shell/src
(no matches)          # exit code 1 = zero platform-specific references
```

## 2. Kernel-OFF packaged editor (no OCCT toolchain needed)

`crates/oep-engine-occ` builds only under the `build-engine` feature; the
workspace default is feature-off, so `oep-app` builds with no C++/OCCT
toolchain. PKG-EDITOR-DESKTOP (2026-12-07) documented that the installers
package the kernel-OFF editor (no OCCT linkage; OCCT static is
acceptance-only). A macOS artifact therefore carries editor parity with the
Windows/Linux installers, not an OCCT port.

## 3. Cross-target check stops at the native C dependency (aws-lc-sys)

```
$ rustup target add aarch64-apple-darwin
$ cargo check --target aarch64-apple-darwin -p oep-app
...
cargo:warning=cc: error: unrecognized command-line option '-arch'; did you mean '-march='?
cargo:warning=cc: error: unrecognized command-line option '-mmacosx-version-min=11.0'
error occurred in cc-rs: command did not execute successfully: "cc" ... \
  "-arch" "arm64" "-mmacosx-version-min=11.0" ...
  (compiling aws-lc-sys 0.46.0 arm assembly: p521/p521_jdouble_alt.S, sha3/sha3_keccak_f1600.S, ...)
```

Dependency path pulled into every desktop binary:

```
aws-lc-sys v0.46.0
└── aws-lc-rs v1.18.2
    └── rustls v0.23.46
        ├── axum-server v0.8.0
        │   └── oep-pdm v0.1.0  (→ oep-app, oep-shell)
        └── tokio-rustls v0.26.6
            └── axum-server v0.8.0 (*)
```

The `-arch arm64 -mmacosx-version-min=11.0` flags are Apple-clang-only; the
Linux `cc` on this host rejects them. Isolith's own Rust code is not reached,
so this is a toolchain gap, not a code gap.

## 4. No macOS build/verify host reachable

- LAN neighbor/ssh-config inventory: Linux/Windows only (U1/GB-10 aarch64,
  Garage Windows VM, Garage Linux VM, NAS, laptop). No Darwin host.
- `.github/workflows/*`: every job `runs-on: ubuntu-latest`; no macOS job,
  no self-hosted Apple runner.
- Cross-compiling an artifact that has never run on macOS is rejected by the
  2027.1.0 packaging card (macos-cli.md) and by this record: it would imply
  support that was not exercised.

## 5. ON APPLE SILICON CI: the release build succeeds (measured 2026-12-07)

The Option B lane (owner decision) was actually built and run on a
GitHub-hosted `macos-latest` (arm64, Apple M-series silicon) runner as part of
DIST-MACOS, replacing the "no macOS CI runner" fact in section 3 for THIS
path:

- `cargo build --release -p oep-app` **succeeded in 3m53s** on the hosted
  Apple silicon runner (run 47923472772). `aws-lc-sys` — the native C dep that
  blocked a Linux cross-build (section 3) — compiles fine natively: Apple
  clang/SDK on the runner accept the `-arch arm64 -mmacosx-version-min=11.0`
  flags that Linux `cc` rejects. This confirms the ADR's conclusion that the
  blocker was a toolchain gap, not a code gap.
- `cargo build --release -p oep-shell --example workbench` also succeeded.
- `cargo test --workspace --lib` **cannot run on macOS as-is**: it fails only
  in `oep-sandbox`'s seccomp tests, which reference Linux-only
  `libc::SYS_*` syscall constants (`SYS_write`, `SYS_mmap`, ...). seccomp(2)
  is a Linux kernel feature; it does not exist on macOS. This is not a defect
  in Isolith code — it is an unsupported-in-workspace-unit form on a platform
  where the sandbox crate is meaningless. `oep-app` does not depend on
  `oep-sandbox`, so the macOS job scopes its unit leg to
  `cargo test -p oep-app --lib` (the crate the artifact ships); the
  full-workspace unit leg stays on the existing ubuntu CI lane.
- Artifact: the lane packages `isolith-<VERSION>-arm64-macos-preview.tar.gz`
  (kernel-OFF editor + workbench CLI, bundled samples, Info.plist bundle,
  ad-hoc codesigned, INSTALL-MACOS.txt + SHA256SUMS inside) via
  `packaging/macos/build-macos.sh`.
- The published artifact is a **preview**: built and unit-tested on Apple
  silicon CI, but not yet window-verified on a real Mac desktop (tracking
  issue #75).

## Files

- `workstreams/release-engineering/packaging/macos-build-decision.md` — the
  ADR (v1.0.1 Ratified; decision: Option B + preview label).
- `workstreams/release-engineering/packaging/macos-cli.md` — historical
  2027.1.0 source-build record, now points at the ADR.
- `docs/decision-records.md` — index row (v1.0.1 Ratified).
- `packaging/macos/build-macos.sh` + `packaging/macos/INSTALL-MACOS.md` — the
  build lane and install notes.
- `.github/workflows/macos-preview.yaml` — the hosted macOS arm64 job.
