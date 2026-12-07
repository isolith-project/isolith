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

## Files

- `workstreams/release-engineering/packaging/macos-build-decision.md` — the
  ADR (decision needed + recommendation).
- `workstreams/release-engineering/packaging/macos-cli.md` — historical
  2027.1.0 source-build record, now points at the ADR.
- `docs/decision-records.md` — index row (v1.0.4).
