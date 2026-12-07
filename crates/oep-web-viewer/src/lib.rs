//! WEB-VIEWER-SPIKE: a wasm32 build of the `oep-viewer` reference CPU
//! renderer, reached from a single self-contained page with a drag-and-drop
//! STL.
//!
//! Path (all local):
//!   STL bytes -> [`stl::parse_stl`] -> positions + triangles
//!            -> `oep_viewer::scene::MeshData` -> `Primitive::from_mesh`
//!            -> [`Scene`] -> `oep_viewer::render::render` -> RGBA pixels
//!
//! The ABI is raw `extern "C"` (no wasm-bindgen): a dependency-free `cdylib`
//! whose glue is a few dozen lines of JS. Nothing here touches the network or
//! the file system; every byte the page shows was computed inside wasm linear
//! memory from the dropped file's bytes.
//!
//! This is a spike, not the production page: the STL reader and render path
//! are exercised on the host by unit tests, and the wasm build + embedded page
//! are produced by `scripts/build-web-viewer.sh`.

use std::sync::Mutex;

use oep_viewer::camera::Camera;
use oep_viewer::render::render;
use oep_viewer::scene::{Aabb, MeshData, Primitive, Scene};

pub mod stl;

/// What the web page last asked us to load: a parseable mesh turned into a
/// viewer [`Scene`] plus honest stats (triangle count, bounds).
struct LoadedModel {
    scene: Scene,
    triangle_count: u32,
    bounds: Option<Aabb>,
}

static MODEL: Mutex<Option<LoadedModel>> = Mutex::new(None);
/// Last rendered frame (RGBA8, row-major). Replaced on every [`oepw_render`].
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static LAST_ERROR: Mutex<String> = Mutex::new(String::new());

fn set_error(msg: impl Into<String>) {
    *LAST_ERROR.lock().unwrap() = msg.into();
}

/// Build the viewer [`Scene`] a dropped STL produced (host-tested path).
///
/// Returns the number of triangles and the world-space AABB so the caller can
/// report honest stats alongside the render.
pub fn scene_from_stl(bytes: &[u8]) -> Result<(Scene, u32, Aabb), String> {
    let (positions, triangles) = stl::parse_stl(bytes)?;
    let triangle_count = triangles.len() as u32;
    let mesh = MeshData {
        positions,
        triangles,
        edges: Vec::new(),
    };
    let prim = Primitive::from_mesh("stl", "stl-part", "stl-body", mesh);
    let bounds = prim.world;
    let scene = Scene {
        primitives: vec![prim],
        bounds: Some(bounds),
    };
    Ok((scene, triangle_count, bounds))
}

/// Frame an orbit camera to the viewer's canonical isometric-ish pose for a
/// given model bounds, with absolute yaw/pitch (radians) supplied by the page.
fn camera_for(bounds: &Aabb, yaw: f64, pitch: f64) -> Camera {
    let mut cam = Camera::framed(bounds);
    cam.yaw = yaw;
    cam.pitch = pitch;
    cam
}

// ---------------------------------------------------------------------------
// Raw extern "C" ABI (consumed by docs-site/viewer.html)
// ---------------------------------------------------------------------------

/// Allocate `len` bytes in wasm linear memory for the page to copy a dropped
/// file into. Returns a raw pointer (0 on zero-length). Memory is owned by
/// wasm; [`oepw_free`] releases it.
#[no_mangle]
pub extern "C" fn oepw_alloc(len: u32) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let mut buf = Vec::<u8>::with_capacity(len as usize);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Release a buffer previously returned by [`oepw_alloc`].
///
/// # Safety
/// `ptr` must come from [`oepw_alloc`] with the same `len` and not be freed
/// twice.
#[no_mangle]
pub unsafe extern "C" fn oepw_free(ptr: *mut u8, len: u32) {
    if ptr.is_null() || len == 0 {
        return;
    }
    drop(Vec::from_raw_parts(ptr, 0, len as usize));
}

/// Parse `len` bytes of STL at `ptr` into the viewer scene.
///
/// Returns 0 on success, non-zero on failure (see [`oepw_error_message`]).
///
/// # Safety
/// `ptr` must be valid for `len` readable bytes (from [`oepw_alloc`]).
#[no_mangle]
pub unsafe extern "C" fn oepw_parse_stl(ptr: *const u8, len: u32) -> i32 {
    if ptr.is_null() && len > 0 {
        set_error("null input pointer");
        return -1;
    }
    let bytes = std::slice::from_raw_parts(ptr, len as usize);
    match scene_from_stl(bytes) {
        Ok((scene, count, bounds)) => {
            *MODEL.lock().unwrap() = Some(LoadedModel {
                scene,
                triangle_count: count,
                bounds: Some(bounds),
            });
            0
        }
        Err(e) => {
            set_error(e);
            -1
        }
    }
}

/// Triangle count of the last successfully parsed model.
#[no_mangle]
pub extern "C" fn oepw_triangle_count() -> u32 {
    MODEL
        .lock()
        .unwrap()
        .as_ref()
        .map_or(0, |m| m.triangle_count)
}

/// Write the model AABB as 6 f64s (minx, miny, minz, maxx, maxy, maxz) into
/// `out`. Writes nothing when no model is loaded.
///
/// # Safety
/// `out` must point at 6 writable f64 slots.
#[no_mangle]
pub unsafe extern "C" fn oepw_bounds(out: *mut f64) {
    let model = MODEL.lock().unwrap();
    let Some(b) = model.as_ref().and_then(|m| m.bounds) else {
        return;
    };
    let vals = [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z];
    for (i, v) in vals.iter().enumerate() {
        *out.add(i) = *v;
    }
}

/// Rasterize the loaded model at `w`x`h` with orbit yaw/pitch (radians) and
/// store the RGBA8 frame internally. Returns 0 on success.
#[no_mangle]
pub extern "C" fn oepw_render(w: u32, h: u32, yaw: f64, pitch: f64) -> i32 {
    let guard = MODEL.lock().unwrap();
    let model = match guard.as_ref() {
        Some(m) => m,
        None => {
            set_error("no model loaded");
            return -2;
        }
    };
    if w == 0 || h == 0 || w as u64 * h as u64 > 1 << 24 {
        set_error("bad render size");
        return -3;
    }
    let cam = camera_for(
        model.bounds.as_ref().expect("model always has bounds"),
        yaw,
        pitch,
    );
    let img = render(&model.scene, &cam, &[], w, h);
    *FRAME.lock().unwrap() = img.data;
    0
}

/// Pointer to the last rendered RGBA8 frame (valid until the next
/// [`oepw_render`]).
#[no_mangle]
pub extern "C" fn oepw_frame_ptr() -> *const u8 {
    FRAME.lock().unwrap().as_ptr()
}

/// Byte length of the last rendered frame (w*h*4).
#[no_mangle]
pub extern "C" fn oepw_frame_len() -> u32 {
    FRAME.lock().unwrap().len() as u32
}

/// Copy the last error message (NUL-terminated) into `out`.
///
/// # Safety
/// `out` must be valid for `capacity` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn oepw_error_message(out: *mut u8, capacity: u32) -> u32 {
    if out.is_null() || capacity == 0 {
        return 0;
    }
    let msg = LAST_ERROR.lock().unwrap().clone();
    let bytes = msg.as_bytes();
    let n = (bytes.len()).min((capacity - 1) as usize);
    for (i, b) in bytes[..n].iter().enumerate() {
        *out.add(i) = *b;
    }
    *out.add(n) = 0;
    n as u32
}

// ---------------------------------------------------------------------------
// Host tests: the exact same code path the wasm runs, proven on the host.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Write a tiny binary STL: 80-byte header, 1 triangle.
    fn tiny_binary_stl() -> Vec<u8> {
        let mut b = vec![0u8; 80];
        b.extend_from_slice(&1u32.to_le_bytes()); // triangle count
                                                  // normal + 3 verts (12 f32) + 2 attr bytes = 50 bytes
        for v in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for c in v {
                b.extend_from_slice(&c.to_le_bytes());
            }
        }
        let normal = [0.0f32, 0.0, 1.0];
        for c in normal {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b.extend_from_slice(&[0u8; 2]);
        b
    }

    #[test]
    fn parses_binary_stl_into_one_triangle() {
        let bytes = tiny_binary_stl();
        let (positions, triangles) = stl::parse_stl(&bytes).expect("parse ok");
        assert_eq!(triangles.len(), 1);
        assert_eq!(positions.len(), 3);
    }

    #[test]
    fn ascii_stl_parses() {
        let ascii = r#"solid tiny
  facet normal 0 0 1
    outer loop
      vertex 0 0 0
      vertex 1 0 0
      vertex 0 1 0
    endloop
  endfacet
endsolid tiny"#;
        let (positions, triangles) = stl::parse_stl(ascii.as_bytes()).expect("parse ok");
        assert_eq!(triangles.len(), 1);
        assert_eq!(positions.len(), 3);
    }

    #[test]
    fn renders_not_all_background() {
        let bytes = tiny_binary_stl();
        let (scene, _count, bounds) = scene_from_stl(&bytes).expect("scene");
        let cam = camera_for(&bounds, 0.6, 0.35);
        let img = render(&scene, &cam, &[], 64, 64);
        assert_eq!(img.data.len(), 64 * 64 * 4);
        // Some pixel differs from the fixed dark background (28,30,34).
        let background = [28, 30, 34, 255];
        assert!(img
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px != &background));
    }

    #[test]
    fn render_size_matches_wxhx4() {
        let bytes = tiny_binary_stl();
        let (scene, _c, bounds) = scene_from_stl(&bytes).unwrap();
        let cam = camera_for(&bounds, 0.0, 0.0);
        let img = render(&scene, &cam, &[], 123, 77);
        assert_eq!(img.data.len(), 123 * 77 * 4);
    }

    #[test]
    fn bad_stl_is_typed_error_not_panic() {
        assert!(stl::parse_stl(b"not an stl at all").is_err());
        assert!(stl::parse_stl(&[]).is_err());
        // A binary STL claiming a huge triangle count short of bytes.
        let mut b = vec![0u8; 84];
        b[80..84].copy_from_slice(&0xFF_FF_FF_FFu32.to_le_bytes());
        assert!(stl::parse_stl(&b).is_err());
    }
}
