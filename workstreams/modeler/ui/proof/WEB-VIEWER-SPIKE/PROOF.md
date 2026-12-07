# WEB-VIEWER-SPIKE — a local-only browser viewer: STL proven, STEP and CGR priced

Branch `dist/web-viewer-spike` (base `github/main` @ 62edf4b). Spike, not the
production page. One self-contained page (`docs-site/viewer.html`) opens a
dropped STL with **zero network**: a wasm32 build of the existing `oep-viewer`
CPU rasterizer (the P6 render seam's reference software renderer) does every
byte of work in this tab.

**The one-line pitch this proves:** drop a CAD file on an HTML page, it renders
on this device, nothing uploaded, nothing fetched — the sovereignty claim as a
single gesture.

## What was built (all in this repo, not a scratch dir)

| artifact | path | notes |
|----------|------|-------|
| wasm spike crate | `crates/oep-web-viewer/` | STL reader (binary+ASCII) → `oep_viewer::Scene` → CPU rasterizer → RGBA; raw `extern "C"` ABI (no wasm-bindgen, zero runtime deps) |
| wgpu gating in viewer | `crates/oep-viewer/Cargo.toml` + `lib.rs` + `backend.rs` | `gpu` feature (default **on** for desktop, so `oep-app`/egui unchanged); `--no-default-features` builds the deterministic std-only renderer for wasm |
| self-contained page template | `docs-site/viewer.template.html` | drag-and-drop, orbit camera, HUD (triangles/parse/render/memory), error surface; **no external asset, no fetch** |
| generated page | `docs-site/viewer.html` | wasm embedded as base64 — ONE file that works from `file://` or the air-gap `oep-docs` site, network off |
| build script | `scripts/build-web-viewer.sh` | `cargo build --target wasm32` + base64-inject → `viewer.html` |
| reproducible 10 MB fixture | `scripts/gen-viewer-fixture.py` | deterministic 200,200-triangle sphere (~10,010,084 B) |
| CDP proof driver | `scripts/cdp-viewer-proof.mjs` | launches headless Chrome, serves over 127.0.0.1, injects a real drop, records the Network domain, screenshots |

## Acceptance 1 — zero network after page load (proven from Chromium CDP)

`scripts/cdp-viewer-proof.mjs` drives a real headless Chrome (158.0.8127.88),
loads `viewer.html` over 127.0.0.1, fires a genuine `drop` carrying the 10 MB
sphere, and logs every `Network.*` event. The recorded HAR (`har.json`):

```json
"session_requests": [ { "after_page_load": false, "method": "GET",
                        "url": "http://127.0.0.1:9441/viewer.html" } ],
"requests_after_page_load": 0
```

Exactly **one request in the whole session** — the document itself. The drop,
the wasm parse, the render, the orbit: **zero** requests. No CDN, no
telemetry, no upload, no favicon request (inline `data:,` favicon kills the
browser's automatic `/favicon.ico` probe). Screenshot of the rendered 10 MB
mesh: `viewer-render-10mb.png`.

The page also works from `file://` (the wasm is inline; there is nothing to
fetch), which the spike means as the "send this one file to a colleague" door.
Verified headless from `file://`: 200,200 triangles, first frame 96.9 ms, and
the only Network-domain event is the file:// document load itself.

## Acceptance 2 — measured bundle size, first-render time, memory (10 MB mesh)

Measured on a ~10 MB binary STL (`10mb-sphere.stl` per
`scripts/gen-viewer-fixture.py`: 10,010,084 B, 200,200 triangles).

| metric | value | how measured |
|--------|-------|--------------|
| wasm size | **134,721 B** raw, **58,296 B** gzip | `stat` + `gzip -c` |
| `viewer.html` (one self-contained file) | **191,588 B** raw, **81,365 B** gzip | `stat` + `gzip -c` |
| STEP free, no CDN, no runtime deps | the wasm crate pulls nothing but `oep-viewer` (std-only) | `cargo tree` |
| parse (bytes → 200,200 triangles) | **20–22 ms** | HUD `parse` (in-page `performance.now`) |
| first render (drop → pixels on canvas) | **98–103 ms** | HUD `first frame` (drop handler start → `putImageData`) |
| JS heap after load | **~37 MB** | HUD `js heap` (`performance.memory.usedJSHeapSize`) |
| wasm linear memory after render (640×480) | **42.8 MB** | `memory.buffer.byteLength` read-back |
| drawn pixels (10 MB sphere) | 37,025 / 307,200 at 640×480 | non-background count read-back |

Interpretation: the CPU rasterizer at interactive canvas sizes on this machine
renders the 200 k-triangle mesh in about **100 ms** — enough for a spin-on-drop
demo; frame pacing for orbit can be at reduced resolution (production concern,
not this spike).

## Acceptance 3 — go/no-go memo: STEP and CGR

Probe wasm builds (same `--release --target wasm32-unknown-unknown`,
`opt-level=s` + `lto=true`) of the real readers, run in Node:

### STEP (P4, `oep-step` → `step-io` + `logos`) — **GO**, priced

- Compiles to wasm and **works**: `oep_step::parse` on the committed
  `crates/oep-archive/tests/fixtures/box-part.step` returned `0` with 12
  triangles in the Node probe.
- **Wasm size: 2,180,670 B (~2.08 MB)** — dominated by `step-io` (a general
  EXPRESS/physical-file parser + `logos` tokenizer), not our code.
- **Tessellation path already exists**: `oep_step` yields `FacetedModel`
  (vertices + triangles) → maps to the same `oep_viewer` mesh path STL uses;
  no new tessellator needed for the faceted lane. So STEP is "same pipeline,
  +1 dependency."
- Estimate to production: add the `oep-step` dep (default-features off) to the
  wasm crate, wire `parse → FacetedModel → MeshData → Scene`. Budget **~2 MB**
  wasm, ~1 engineer-day of gluing + byte fixtures. The 10 MB-model target still
  fits in wasm memory (see memory column above).
- Watch item: `step-io` is the lock-in point (pinned `=0.2.5`); the ~2 MB is
  real even before our first byte of STEP-specific code.

### CGR (P2, `oep-cgr`) — **GO**, trivial

- Compiles to wasm: **29,332 B (~29 KB)** — the clean-room reader is pure byte
  parsing with std `Vec`/slice only in the extract path (writers use
  `std::io::Write` but the read lane does not; the modern `extract_modern`
  lane is the same shape).
- **Decode path**: `oep_cgr::mesh::extract` → indexed-triangle `Mesh` → feed
  the same `MeshData`/`Primitive` path. No tessellation step exists or is
  needed — CGR *is* a tessellation container (`gltf` is a sibling module in
  the same crate).
- Typed-reject verified in the wasm probe (junk bytes → error code, no panic).
- Estimate: **~30 KB** of wasm, well under a day to wire; the `locate` +
  `modern` paths for current-era CGR must be included (that is the real scope:
  not size, but the `V5_CFV2` grammar coverage).

### Summary

| format | wasm possible? | sized as | work to production |
|--------|----------------|----------|--------------------|
| STL | proven, shipped in this spike | 135 KB (whole viewer+reader) | — base for the others |
| STEP | **yes** | ~2 MB (reader alone) | wire facets → existing mesh path; ~1 day |
| CGR | **yes** | ~29 KB (reader alone) | wire extract → existing mesh path; <1 day, plus modern-era grammar coverage |

All three are **GO**; no format forces a local server, a native extension, or a
CDN. The wasm-viability question that motivated the spike ("wasm vs local
server") is answered: wasm, for every target lane.

## Deliberate spike limits (out of the production page's scope)

- STL only in the shipped page (STEP/CGR readers proven wasm-runnable but not
  wired into the page — that is the production card's work).
- Painter's-algorithm rasterizer: fine for a drop demo, not a framerate
  target; real-time orbit will need lower-res frames or the GPU backend later.
- No assemblies (multi-file), no CAD editing, nothing hosted publicly.

## Gate status

- `cargo test -p oep-web-viewer` — **9/9 green** (STL parse binary+ASCII,
  truncation/non-finite/too-short rejects, render not-all-background, size
  exactness) on the host, same code the wasm runs.
- `oep-viewer` gating: `cargo check -p oep-viewer` (gpu on) and
  `--no-default-features` (cpu-only) both green; full `cargo check --workspace`
  green (both feature sets), so `oep-app`/egui/wgpu desktop builds are
  untouched.
- `cargo clippy -p oep-web-viewer --all-targets -- -D warnings` clean;
  `cargo fmt --all` clean.
- Proof assets committed here: `har.json`, `viewer-render-10mb.png`;
  reproducible by `scripts/build-web-viewer.sh` + `scripts/gen-viewer-fixture.py`
  + `scripts/cdp-viewer-proof.mjs`.
