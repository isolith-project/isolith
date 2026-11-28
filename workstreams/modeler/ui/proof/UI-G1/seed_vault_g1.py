#!/usr/bin/env python3
"""UI-G1 capture seeding: populate a local vault (an oep-pdm on loopback with a
persist dir) with exactly two items, LocalA and LocalB, each one STEP revision,
through the P8 REST API v1 contract over a real socket.

Usage: seed_vault_g1.py --port PORT --persist DIR [--step PATH]

The caller starts `oep-pdm --addr 127.0.0.1:PORT --persist-dir DIR --no-auth`
first (the capture script does), runs this tool to seed, then stops it: the
persist dir keeps the items so the Isolith app can reopen the same vault.
"""
import argparse
import base64
import http.client
import json
import os
import sys

API = "/api/v1"


def post(port, path, payload):
    body = json.dumps(payload).encode("utf-8")
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    conn.request("POST", API + path, body=body, headers={
        "Content-Type": "application/json",
    })
    resp = conn.getresponse()
    data = resp.read()
    conn.close()
    if resp.status not in (200, 201):
        raise SystemExit(f"seed: POST {path} -> {resp.status}: {data.decode(errors='replace')}")
    return json.loads(data)


def seed_item(port, name, step_path):
    step_bytes = open(step_path, "rb").read()
    b64 = base64.b64encode(step_bytes).decode("ascii")
    item = post(port, "/items", {"name": name, "kind": "part"})
    item_id = item["id"]
    rev = post(port, f"/items/{item_id}/revisions", {
        "state": "working",
        "comment": "seed",
        "created_by": "seed",
        "file": {
            "filename": f"{name}.step",
            "format": "step",
            "content_type": "application/octet-stream",
            "content": b64,
        },
    })
    print(f"seeded {name} id={item_id} rev={rev['number']}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--persist", required=True)
    ap.add_argument("--step", required=True)
    args = ap.parse_args()
    if not os.path.isdir(args.persist):
        raise SystemExit(f"seed: persist dir {args.persist} missing")
    seed_item(args.port, "LocalA", args.step)
    seed_item(args.port, "LocalB", args.step)
    print("seed OK")
    sys.exit(0)


if __name__ == "__main__":
    main()
