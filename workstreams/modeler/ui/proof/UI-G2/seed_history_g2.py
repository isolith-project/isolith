#!/usr/bin/env python3
"""UI-G2 capture seeding: populate a local vault (an oep-pdm on loopback with a
persist dir) with ONE item carrying THREE revisions, one item for the lock
refusal scenario, through the P8 REST API v1 contract over a real socket.

Usage: seed_history_g2.py --port PORT --persist DIR [--oepdoc PATH]

The caller starts `oep-pdm --addr 127.0.0.1:PORT --persist-dir DIR --no-auth`
first (the capture script does), runs this tool to seed, then stops it: the
persist dir keeps the items so the Isolith app can reopen the same vault.

Seeds:
- HistPart   : three distinct `.oepdoc` revisions (mk1, mk2, mk3) so the
               history panel lists three rows with real digests and sizes.
- LockedPart : one `.oepdoc` revision (for the restore-while-locked test).
"""
import argparse
import base64
import http.client
import json
import os
import sys


def post(port, path, payload):
    body = json.dumps(payload).encode("utf-8")
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    conn.request("POST", "/api/v1" + path, body=body, headers={
        "Content-Type": "application/json",
    })
    resp = conn.getresponse()
    data = resp.read()
    conn.close()
    if resp.status not in (200, 201):
        raise SystemExit(f"seed: POST {path} -> {resp.status}: {data.decode(errors='replace')}")
    return json.loads(data)


def doc_bytes(part_name):
    return json.dumps({
        "format": "oep-geo",
        "version": 1,
        "units": "mm",
        "parts": [{"id": "p1", "name": part_name, "part_number": None,
                   "body_ids": [], "feature_ids": []}],
        "bodies": [], "features": [], "assemblies": [], "drawings": [],
    }).encode("utf-8")


def seed_item(port, name, revisions, comment):
    item = post(port, "/items", {"name": name, "kind": "part"})
    item_id = item["id"]
    for rev in revisions:
        payload = doc_bytes(rev)
        post(port, f"/items/{item_id}/revisions", {
            "state": "working",
            "comment": comment,
            "created_by": "seed",
            "file": {
                "filename": f"{name}.oepdoc",
                "format": "oepdoc",
                "content_type": "application/octet-stream",
                "content": base64.b64encode(payload).decode("ascii"),
            },
        })
        sha = __import__("hashlib").sha256(payload).hexdigest()
        print(f"seeded {name} rev sha256={sha} size={len(payload)}")
    print(f"seeded {name}: {len(revisions)} revisions")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--persist", required=True)
    ap.add_argument("--only", default=None, help="seed only this item name")
    args = ap.parse_args()
    if not os.path.isdir(args.persist):
        raise SystemExit(f"seed: persist dir {args.persist} missing")
    if args.only in (None, "HistPart"):
        seed_item(args.port, "HistPart", ["bracket-mk1", "bracket-mk2", "bracket-mk3"], "seed history")
    if args.only in (None, "LockedPart"):
        seed_item(args.port, "LockedPart", ["bracket-mk1", "bracket-mk2"], "seed locked")
    print("seed OK")
    sys.exit(0)


if __name__ == "__main__":
    main()
