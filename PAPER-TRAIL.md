# Paper trail

The internal paper trail does not live in this repository. Decision records,
reverse-engineering notes, per-milestone evidence, integration logs, status
snapshots and wave checkpoints are archived on the internal NAS under
`01 Archive/Dad/Business/Isolith/99 Archive/paper-trail/`, with
`manifest.json` and `SHA256SUMS`. The vault note
`Topics/Isolith/Paper Trail Index` is the human index.

The repository keeps product source, product documentation and product
verification. Product acceptance tests assert a small set of proof artifacts,
so those stay in tree. New records go to the archive, never into
`workstreams/*/proof`, `docs/re-notes` or `docs/status`.

## Verify the archive

```sh
OEP_PAPER_ARCHIVE="/path/to/paper-trail" \
  python3 scripts/paper-harness.py verify --root "$OEP_PAPER_ARCHIVE"
```

The harness checks every file in `SHA256SUMS`. Record-content checks in the
test suite run only when `OEP_PAPER_ARCHIVE` is set; repository CI verifies
product behaviour and skips archived-record checks.

## Wave close

```sh
OEP_PAPER_ARCHIVE="/path/to/paper-trail" \
  python3 python/oep_tooling/wave_checkpoint.py checkpoint --wave N --branch wave/N
```

The checkpoint manifest and report are written into the archive. The tool
refuses to write into the repository.

## Retained product verification

These paths remain in the repository because product acceptance tests read
them. They are verification evidence, not the paper trail.

| Path | Why it stays |
| --- | --- |
| `docs/layout.md` | Repository layout map linked from the README. |
| `docs/re-notes/oep-workbench-help-index.md` | Generated help index shipped with the editor. |
| `docs/compute/workers/proof/` | Batch and vault-snapshot proof asserted by worker tests. |
| `docs/delivery/disaster-recovery/proof/archive/` | DR restore fixture asserted by the brand scan. |
| `workstreams/compute/gpu/proof/` | Checkpoint and resume artifacts asserted by acceptance tests. |
| `workstreams/compute/workers/proof/` | Render-worker screenshots asserted by acceptance tests. |
| `workstreams/delivery/airgap/proof/` | Air-gap install proof asserted by acceptance tests. |
| `workstreams/geometry-core/viewer/proof/` | Preview-viewer screenshots asserted by acceptance tests. |
| `workstreams/delivery/update-checker/proof/video/` | Update-checker transcript fixtures asserted by the brand scan. |
| `workstreams/pdm/service/proof/health.json` | Web-stack health proof asserted by acceptance tests. |
| `workstreams/pdm/sync/proof/airgap-proof.json` | Hybrid-cloud role proof asserted by acceptance tests. |
| `workstreams/pdm/web/proof/` | Web UI screenshots and exported pages asserted by acceptance tests. |
| `workstreams/release-engineering/proof/` | Release rehearsal and end-to-end proof asserted by release tests. |
| `workstreams/security/proof/` | Signed-release, export-control and SBOM proof asserted by security tests. |
