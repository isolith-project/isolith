#!/usr/bin/env python3
"""UI-G3 capture seeding: prepare a NON-INTERACTIVE real-binary crash/capture
session.

Scenario the app will run: a LOCAL vault (mode=local, persist dir under the
config dir) with ONE item `CrashPart` at revision 1 (the revision a user would
have opened), plus a pre-seeded autosave RECOVERY FILE and unclean marker, so
the first app launch skips straight to the recovery offer (the recovery file
carries the EDITED document a user left unsaved).

Usage:
  seed_recovery_g3.py --cfg DIR [--saved-at 2026-11-29T00:00:00Z]
                      [--part crash-recovered]

The caller (capture/crash script) starts its own `oep-pdm --persist-dir
DIR/vault` for seeding on a throwaway port, then this tool seeds the item and
the autosave state, then the caller stops the throwaway service so the app's
own spawn on the pinned loopback port takes over.
"""
import argparse
import base64
import hashlib
import http.client
import json
import os
import sys

RECOVERY_FORMAT = "isolith-recovery"
RECOVERY_VERSION = 1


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


def oepdoc_bytes(part_name):
    """Canonical oepdoc JSON (the same shape the wave-G seeders use, parseable
    by oep_import::Document::from_json_pretty)."""
    return json.dumps({
        "format": "oep-geo",
        "version": 1,
        "units": "mm",
        "parts": [{"id": "p1", "name": part_name, "part_number": None,
                   "body_ids": [], "feature_ids": []}],
        "bodies": [], "features": [], "assemblies": [], "drawings": [],
    }).encode("utf-8")


def seed_item(port, persist, name, part_name):
    item = post(port, "/items", {"name": name, "kind": "part"})
    item_id = item["id"]
    payload = oepdoc_bytes(part_name)
    post(port, f"/items/{item_id}/revisions", {
        "state": "working",
        "comment": "seed",
        "created_by": "seed",
        "file": {
            "filename": f"{name}.oepdoc",
            "format": "oepdoc",
            "content_type": "application/octet-stream",
            "content": base64.b64encode(payload).decode("ascii"),
        },
    })
    print(f"seeded {name} rev1 part={part_name} sha256="
          f"{hashlib.sha256(payload).hexdigest()} size={len(payload)}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, required=True, help="oep-pdm seeding port")
    ap.add_argument("--cfg", required=True, help="config dir (the app's ISOLITH_CONFIG_DIR)")
    ap.add_argument("--saved-at", default="2026-11-29T00:00:00Z",
                    help="fixed autosave timestamp for byte-identical captures")
    ap.add_argument("--part", default="crash-recovered",
                    help="part name in the pre-seeded EDITED recovery content")
    args = ap.parse_args()

    vaultdir = os.path.join(args.cfg, "vault")
    if not os.path.isdir(vaultdir):
        raise SystemExit(f"seed: vault persist dir {vaultdir} missing")

    seed_item(args.port, vaultdir, "CrashPart", "bracket-orig")

    # The user's EDITED (unsaved) document goes into the recovery file.
    edited_doc = oepdoc_bytes(args.part).decode("utf-8")
    edited_sha = hashlib.sha256(edited_doc.encode("utf-8")).hexdigest()

    asave = os.path.join(args.cfg, "autosave")
    os.makedirs(asave, exist_ok=True)
    envelope = {
        "format": RECOVERY_FORMAT,
        "version": RECOVERY_VERSION,
        "document": "CrashPart",
        "base_revision": "1",
        "filename": "CrashPart.oepdoc",
        "saved_at": args.saved_at,
        "doc_json": edited_doc,
        "doc_sha256": edited_sha,
    }
    with open(os.path.join(asave, "recovery.json"), "w", encoding="utf-8") as fh:
        json.dump(envelope, fh, separators=(",", ":"))
    with open(os.path.join(asave, "exit_unclean.marker"), "w", encoding="utf-8") as fh:
        fh.write("unclean\n")

    with open(os.path.join(args.cfg, "vault.conf"), "w", encoding="utf-8") as fh:
        fh.write(f"mode=local\npath={vaultdir}\n")

    rec_path = os.path.join(asave, "recovery.json")
    print(f"pre-seeded recovery: {rec_path}")
    print(f"  document=CrashPart base_revision=1 saved_at={args.saved_at}")
    print(f"  doc_sha256={edited_sha} size={os.path.getsize(rec_path)}")
    print(f"  marker: {os.path.join(asave, 'exit_unclean.marker')}")
    print("seed OK")
    sys.exit(0)


if __name__ == "__main__":
    main()
