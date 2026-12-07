#!/usr/bin/env python3
"""WEB-VIEWER-SPIKE fixture generator: emit a deterministic ~10 MB binary STL
(a lat-long sphere) so the measured bundle / first-render / memory numbers in
PROOF.md are reproducible without committing a 10 MB blob into git.

Usage: scripts/gen-viewer-fixture.py [out.stl]   (default: prints to stdout)
Deterministic: same ring/segment counts always yield the same bytes.
"""
import math
import struct
import sys

RINGS = 350
SEGS = 286
RADIUS = 50.0


def sphere(rings, segs, radius):
    tris = []

    def pt(th, ph):
        return (
            radius * math.sin(th) * math.cos(ph),
            radius * math.sin(th) * math.sin(ph),
            radius * math.cos(th),
        )

    for i in range(rings):
        theta0 = math.pi * i / rings
        theta1 = math.pi * (i + 1) / rings
        for j in range(segs):
            phi0 = 2.0 * math.pi * j / segs
            phi1 = 2.0 * math.pi * (j + 1) / segs
            a = pt(theta0, phi0)
            b = pt(theta0, phi1)
            c = pt(theta1, phi1)
            d = pt(theta1, phi0)
            tris.append([a, b, c])
            tris.append([a, c, d])
    return tris


def main():
    tris = sphere(RINGS, SEGS, RADIUS)
    n = len(tris)
    out = bytearray(80)  # standard all-zero binary-STL header
    out += struct.pack("<I", n)  # triangle count at offset 80
    for a, b, c in tris:
        u = (b[0] - a[0], b[1] - a[1], b[2] - a[2])
        v = (c[0] - a[0], c[1] - a[1], c[2] - a[2])
        nx = u[1] * v[2] - u[2] * v[1]
        ny = u[2] * v[0] - u[0] * v[2]
        nz = u[0] * v[1] - u[1] * v[0]
        l = math.sqrt(nx * nx + ny * ny + nz * nz) or 1.0
        out += struct.pack("<3f", nx / l, ny / l, nz / l)
        for p in (a, b, c):
            out += struct.pack("<3f", *p)
        out += struct.pack("<H", 0)
    data = bytes(out)
    if len(sys.argv) > 1:
        with open(sys.argv[1], "wb") as fh:
            fh.write(data)
        print(f"wrote {sys.argv[1]} ({len(data)} bytes, {n} triangles)")
    else:
        sys.stdout.buffer.write(data)


if __name__ == "__main__":
    main()
