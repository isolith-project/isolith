# oep-web-viewer — WEB-VIEWER-SPIKE wasm32 build of the oep-viewer CPU renderer

**Spike, not the production page.** Proof that the existing deterministic
`oep-viewer` CPU rasterizer (the P6 render seam's documented escape hatch)
compiles to `wasm32-unknown-unknown` and renders a dropped STL with zero
network, zero upload, zero CDN.

Deliverables that build on this crate:

- `viewer.html` (generated from `docs-site/viewer.template.html`) embeds this
  crate's compiled wasm as base64, so the page is ONE self-contained file that
  works from `file://` and from the air-gap `oep-docs` site.
- `crates/oep-web-viewer` is the wasm32 `cdylib` (also an `rlib` so the STL
  reader and render path are unit-tested on the host).
- `scripts/build-web-viewer.sh` rebuilds wasm + regenerates the page.
- The PROOF memo and measurements live in
  `workstreams/modeler/ui/proof/WEB-VIEWER-SPIKE/PROOF.md`.

## Why this path

`oep-viewer`'s reference renderer is `std`-only and deterministic (painter's
algorithm, f64). Its wgpu GPU backend is excluded for the web build via the
crate's `gpu` feature (default on for desktop, off here). What the wasm does:

1. parse binary/ASCII STL bytes → `Vec<[f32; 3]>` positions + indexed triangles
2. wrap them in `oep_viewer::scene::MeshData` → `Primitive::from_mesh` → `Scene`
3. frame an orbit `Camera` to the scene bounds and rasterize with
   `oep_viewer::render::render`

No CAD kernel, no tessellator, no file IO: bytes in, RGBA pixels out, entirely
inside wasm linear memory.

## Building

```sh
# install the target once
rustup target add wasm32-unknown-unknown
# build the spike (host unit tests first)
cargo test -p oep-web-viewer
# build the wasm
scripts/build-web-viewer.sh        # emits docs-site/viewer.html (self-contained)
```

## ABI (raw `extern "C"`, no wasm-bindgen)

- `oepw_alloc(len) -> ptr`  — reserve `len` bytes in wasm memory (for the input file)
- `oepw_free(ptr, len)`     — release
- `oepw_parse_stl(ptr, len) -> i32` — 0 ok; stores scene + stats internally
- `oepw_triangle_count() -> u32`
- `oepw_bounds(out_ptr)`    — 6 f64s: minx,miny,minz,maxx,maxy,maxz
- `oepw_render(w, h, yaw, pitch, out_ptr) -> i32` — RGBA8 into out_ptr (w*h*4 bytes)
- `oepw_error_string(out_ptr, capacity) -> u32` — last error text

All pure compute; nothing touches the network or the file system.
