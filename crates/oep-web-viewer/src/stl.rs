//! Deterministic, clean-room STL reader (binary + ASCII) feeding the web
//! viewer's canonical `Vec<[f32; 3]>` positions + `Vec<[u32; 3]>` triangles.
//!
//! STL is the smallest neutral mesh format: 50 bytes per triangle in binary
//! (normal + 3 vertices + attribute, all little-endian f32), or the
//! `solid ... facet ... vertex` ASCII spelling. Tolerant-failure doctrine:
//! any input yields a `Result`, never a panic and never fabricated geometry —
//! values that do not parse as finite numbers are a typed error.

/// Why an STL could not be parsed. Deliberately narrow: sizes, structure and
/// numeric validity — everything a byte→mesh reader needs to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StlError {
    /// Input was empty or far too short to even carry a header.
    TooShort,
    /// Binary STL claimed `count` triangles but the slice ends first.
    Truncated {
        /// Claimed triangle count.
        declared: u32,
        /// Bytes available for triangle data.
        available: usize,
        /// Bytes actually required for the claimed count.
        required: usize,
    },
    /// ASCII path met a structure token it cannot handle.
    BadSyntax {
        /// Line number of the offending token.
        line: usize,
        /// The offending content (trimmed, capped).
        got: String,
    },
    /// A numeric field was not a finite f32.
    NonFinite {
        /// Where the bad value appeared.
        field: &'static str,
        /// The raw text that failed to parse.
        raw: String,
    },
}

impl std::fmt::Display for StlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StlError::TooShort => write!(f, "STL: input too short to be a file"),
            StlError::Truncated {
                declared,
                available,
                required,
            } => write!(
                f,
                "STL: binary file truncated: claimed {declared} triangles, need {required} bytes, got {available}"
            ),
            StlError::BadSyntax { line, got } => {
                write!(f, "STL: unexpected token on line {line}: {got:?}")
            }
            StlError::NonFinite { field, raw } => {
                write!(f, "STL: non-finite {field} value: {raw:?}")
            }
        }
    }
}

impl std::error::Error for StlError {}

impl From<StlError> for String {
    fn from(e: StlError) -> Self {
        e.to_string()
    }
}

/// Canonical web-viewer mesh: unshared triangle soup as indexed positions.
pub type TriangleMesh = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// Parse either STL spelling into `(positions, triangles)`.
///
/// A binary triangle produces an unshared triangle (3 vertices), which is the
/// natural shape of the format; a ~10 MB binary mesh is a few hundred thousand
/// triangles and stays well inside wasm linear memory.
pub fn parse_stl(bytes: &[u8]) -> Result<TriangleMesh, StlError> {
    if bytes.len() < 84 {
        return Err(StlError::TooShort);
    }
    // Binary detection: an ASCII file starts with "solid"; anything else with
    // enough length is treated as binary (the header is 80 bytes + count; an
    // ASCII file that begins "solid" but is malformed routes to the ASCII
    // parser, which rejects it with a syntax error).
    let head5 = &bytes[..5];
    if head5.eq_ignore_ascii_case(b"solid") {
        parse_ascii(bytes)
    } else {
        parse_binary(bytes)
    }
}

/// Parse a binary STL: 80-byte header, u32 LE triangle count, then per
/// triangle 12 f32 (normal + 3 vertices) + 2 attribute bytes.
fn parse_binary(bytes: &[u8]) -> Result<TriangleMesh, StlError> {
    if bytes.len() < 84 {
        return Err(StlError::TooShort);
    }
    let count_raw = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]);
    let tri_bytes = (count_raw as usize)
        .checked_mul(50)
        .ok_or(StlError::TooShort)?;
    let available = bytes.len().saturating_sub(84);
    if available < tri_bytes {
        return Err(StlError::Truncated {
            declared: count_raw,
            available,
            required: tri_bytes,
        });
    }
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity((count_raw as usize) * 3);
    let mut triangles: Vec<[u32; 3]> = Vec::with_capacity(count_raw as usize);
    let mut off = 84usize;
    let mut tri = [0u32; 3];
    for v_idx in 0..count_raw as usize {
        off += 12; // face normal (unused for rendering)
        for slot in tri.iter_mut() {
            let xyz = read_f32x3(bytes, off, "vertex")?;
            *slot = positions.len() as u32;
            positions.push(xyz);
            off += 12;
        }
        triangles.push(tri);
        off += 2; // 2-byte attribute count
        let _ = v_idx;
    }
    Ok((positions, triangles))
}

/// Read one 3-f32 little-endian vertex, rejecting non-finite values.
fn read_f32x3(bytes: &[u8], off: usize, field: &'static str) -> Result<[f32; 3], StlError> {
    let mut xyz = [0f32; 3];
    for (i, slot) in xyz.iter_mut().enumerate() {
        let base = off + i * 4;
        let v = f32::from_le_bytes([
            bytes[base],
            bytes[base + 1],
            bytes[base + 2],
            bytes[base + 3],
        ]);
        if !v.is_finite() {
            return Err(StlError::NonFinite {
                field,
                raw: v.to_string(),
            });
        }
        *slot = v;
    }
    Ok(xyz)
}

/// Parse an ASCII STL: `solid`, `facet normal`, `outer loop`, three
/// `vertex x y z`, `endloop`, `endfacet`, `endsolid`.
fn parse_ascii(bytes: &[u8]) -> Result<TriangleMesh, StlError> {
    let text = std::str::from_utf8(bytes).map_err(|_| StlError::BadSyntax {
        line: 1,
        got: "<invalid utf-8>".into(),
    })?;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut loop_verts: Vec<u32> = Vec::with_capacity(3);

    for (lineno, raw) in text.lines().enumerate() {
        let mut it = raw.split_whitespace();
        let Some(kw) = it.next() else {
            continue; // blank
        };
        match kw {
            // Structural keywords we don't need to interpret for the mesh.
            "solid" | "endsolid" | "facet" | "normal" | "outer" | "endloop" | "endfacet"
            | "loop" => {}
            "vertex" => {
                let mut i = 0;
                let mut xyz = [0f32; 3];
                for tok in it {
                    let v = tok.parse::<f32>().map_err(|_| StlError::NonFinite {
                        field: "vertex",
                        raw: tok.to_string(),
                    })?;
                    if !v.is_finite() {
                        return Err(StlError::NonFinite {
                            field: "vertex",
                            raw: tok.to_string(),
                        });
                    }
                    if i < 3 {
                        xyz[i] = v;
                    }
                    i += 1;
                }
                if i != 3 {
                    return Err(StlError::BadSyntax {
                        line: lineno + 1,
                        got: kw.to_string(),
                    });
                }
                positions.push(xyz);
                loop_verts.push((positions.len() - 1) as u32);
                if loop_verts.len() == 3 {
                    triangles.push([loop_verts[0], loop_verts[1], loop_verts[2]]);
                    loop_verts.clear();
                }
            }
            other => {
                return Err(StlError::BadSyntax {
                    line: lineno + 1,
                    got: other.to_string(),
                });
            }
        }
    }
    if triangles.is_empty() {
        return Err(StlError::TooShort);
    }
    Ok((positions, triangles))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1-triangle binary STL (normal + 3 verts + attr block).
    fn tiny_binary_stl() -> Vec<u8> {
        let mut b = vec![0u8; 80];
        b.extend_from_slice(&1u32.to_le_bytes()); // triangle count
        let normal = [0.0f32, 0.0, 1.0];
        let verts = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        for c in normal {
            b.extend_from_slice(&c.to_le_bytes());
        }
        for v in verts {
            for c in v {
                b.extend_from_slice(&c.to_le_bytes());
            }
        }
        b.extend_from_slice(&[0u8; 2]);
        b
    }

    #[test]
    fn binary_round_trip_shape() {
        let (p, t) = parse_stl(&tiny_binary_stl()).unwrap();
        assert_eq!(t, vec![[0, 1, 2]]);
        assert_eq!(p.len(), 3);
        assert_eq!(p[1], [1.0, 0.0, 0.0]);
    }

    #[test]
    fn ascii_parses_three_vertices() {
        let ascii = r#"solid t
  facet normal 0 0 1
    outer loop
      vertex 1 2 3
      vertex 4 5 6
      vertex 7 8 9
    endloop
  endfacet
endsolid t"#;
        let (p, t) = parse_stl(ascii.as_bytes()).unwrap();
        assert_eq!(t, vec![[0, 1, 2]]);
        assert_eq!(p[0], [1.0, 2.0, 3.0]);
    }

    #[test]
    fn rejects_empty_and_garbage() {
        assert!(matches!(parse_stl(&[]), Err(StlError::TooShort)));
        assert!(parse_stl(b"not stl at all").is_err());
    }

    #[test]
    fn rejects_declared_larger_than_data() {
        let mut b = vec![0u8; 84];
        b[80..84].copy_from_slice(&100u32.to_le_bytes());
        assert!(matches!(
            parse_stl(&b),
            Err(StlError::Truncated { declared: 100, .. })
        ));
    }
}
