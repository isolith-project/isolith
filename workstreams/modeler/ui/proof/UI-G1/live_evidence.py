#!/usr/bin/env python3
"""UI-G1 live-evidence capture: the second-client lock refusal, the assigned
revision on check in, and the byte-exact reopen, all against a REAL oep-pdm
service over a real socket (no mocks). Prints the quoted lines PROOF.md uses."""
import base64, hashlib, http.client, json, os, subprocess, sys, time

def req(port, method, path, body=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    payload = json.dumps(body).encode() if body is not None else None
    headers = {"Content-Type": "application/json"} if body is not None else {}
    c.request(method, path, body=payload, headers=headers)
    r = c.getresponse(); data = r.read(); c.close()
    return r.status, data

persist = "/tmp/ui_g1_evidence"; os.system(f"rm -rf {persist}")
port = 26007
srv = subprocess.Popen(["target/debug/oep-pdm", "--addr", f"127.0.0.1:{port}",
                        "--persist-dir", persist, "--no-auth"],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(100):
        try:
            if req(port, "GET", "/api/v1/health")[0] == 200: break
        except Exception: pass
        time.sleep(0.05)
    step = open("demos/editor-sketch-extrude/edpart.step","rb").read()
    st, d = req(port, "POST", "/api/v1/items", {"name":"QuotePart","kind":"part"})
    iid = json.loads(d)["id"]
    req(port, "POST", f"/api/v1/items/{iid}/revisions", {
        "state":"working","comment":"seed","created_by":"seed",
        "file":{"filename":"QuotePart.step","format":"step",
                "content_type":"application/octet-stream","content": base64.b64encode(step).decode()}})
    st, d = req(port, "POST", f"/api/v1/items/{iid}/lock", {"holder":"alice"})
    print("alice first check out        :", st, json.loads(d)["holder"])
    st, d = req(port, "POST", f"/api/v1/items/{iid}/lock", {"holder":"bob"})
    print("bob second check out status  :", st)
    print("bob refusal (quoted)         :", json.loads(d)["error"]["message"])
    # The edited document the UI checks in (canonical oepdoc bytes with the
    # renamed part, the byte-identical reopen target).
    doc = json.dumps({"app":"oep-geo","version":1,"parts":[{"name":"bracket-mk3"}]}).encode()
    written_sha = hashlib.sha256(doc).hexdigest()
    st, d = req(port, "POST", f"/api/v1/items/{iid}/revisions", {
        "state":"working","comment":"check in from the Isolith UI","created_by":"oep-adapter",
        "file":{"filename":"QuotePart.oepdoc","format":"oepdoc",
                "content_type":"application/octet-stream","content": base64.b64encode(doc).decode()}})
    rev = json.loads(d)["number"]
    print("check in assigned revision   :", rev)
    # Reopen the latest revision: the raw bytes served are the oepdoc JSON.
    st, raw = req(port, "GET", f"/api/v1/items/{iid}/file/latest")
    reopened_sha = hashlib.sha256(raw).hexdigest()
    print("reopen latest status         :", st)
    print("reopen bytes sha256          :", reopened_sha)
    print("written  bytes sha256        :", written_sha)
    print("bytes match what was written :", reopened_sha == written_sha)
    print("reopen names bracket-mk3     :", b"bracket-mk3" in raw)
finally:
    srv.kill(); srv.wait()
