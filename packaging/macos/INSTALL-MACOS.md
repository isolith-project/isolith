# Isolith macOS preview — install and first run

**This is a PREVIEW build.** It is compiled on Apple-silicon (arm64) CI and
ad-hoc code-signed. It has **NOT yet been verified on a real Mac desktop.**

That gap is tracked by
[issue #75 — "macOS preview: confirm first run"](https://github.com/isolith-project/isolith/issues/75).
Until that issue carries a confirmed first-run screenshot (bracket model open,
macOS version + chip, clean close), everything on the macOS row of the
download page is a preview, not a shipped claim. The preview label is
enforced mechanically by `scripts/check-platform-claims.py`; removing it
requires the first-run evidence, not a code change (see
`workstreams/release-engineering/packaging/macos-build-decision.md` section 7).

## What is inside the archive

- `Isolith.app` — the editor GUI plus the `oep-workbench` interchange CLI
- `INSTALL-MACOS.txt` — this note, generated with the version string
- `SHA256SUMS` — checksums for the shipped files

## Verify before you run

```
shasum -a 256 -c SHA256SUMS
```

All files must report `OK`. If any line says `FAILED`, the file is not the
file the release signed — stop and re-download from the Isolith release page.

## Install

1. Expand the archive (double-click in Finder, or `tar xzf
   isolith-<VERSION>-arm64-macos-preview.tar.gz`).
2. Copy the app to Applications:
   ```
   mv Isolith.app /Applications/
   ```

## First launch — Gatekeeper will warn (expected)

The app is **not signed by Apple** (no Developer ID, no notarization — paid
Apple Developer Program signing is out of scope for this release). macOS
Gatekeeper will block the first launch. That warning is expected. Do not
weaken Gatekeeper globally; allow this one file instead:

- Right-click `Isolith.app` in Finder, choose **Open**, then **Open** in the
  dialog; or, from the terminal:
  ```
  xattr -dr com.apple.quarantine /Applications/Isolith.app
  ```

3. Launch Isolith. On first launch it starts its own local PDM on
   127.0.0.1 and opens a local vault — no prompts, no config file.
4. Open the bundled bracket sample:
   File → Open, then
   `/Applications/Isolith.app/Contents/Resources/examples/bracket/bracket.oepdoc`
   (or launch from the terminal and open from there).

Close the window; Isolith exits cleanly. Verify the checksum before
installing, exactly as with the Windows SmartScreen flow.
