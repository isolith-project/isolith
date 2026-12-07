# PKG-PUBLISH published-byte verification record (scope 5)

Card: t_19c95769. Date: 2026-12-07. Release: v2027.1.1.
Everything below reads the PUBLISHED release over HTTPS; nothing reads the
build tree.

Release URL: https://github.com/isolith-project/isolith/releases/tag/v2027.1.1
Asset base: https://github.com/isolith-project/isolith/releases/download/v2027.1.1

## 1. Every asset downloads and matches its signed checksum

`scripts/release/download-and-verify.sh --url <base> --dir /tmp/pub-verify`
reports, for all 7 assets, `sha256 -c SHA256SUMS` = all OK, and gpg detached
signature OK for every asset (key fingerprint 9898A66D42D6FFD3EC5EA78278110F3ADAC1EE92).

```
2027.1.1.classification.toml  sig OK / hash OK
2027.1.1.json                 sig OK / hash OK
isolith-2027.1.1-x86_64.msi   sig OK / 49294bd19a03a5e4bde28145126c85186f705cb17a199eaa99c5d6f41d100c75
isolith-2027.1.1-x86_64.AppImage       sig OK / 0fa849cf3bbce092d885e2d644df473de1b178209bad562341a924de9d7d141a
isolith-2027.1.1-aarch64.AppImage      sig OK / cc634698a60ad9cc21234e9c8ca99555c757903803e74820aaa7367187010ed6
isolith-oep-2027.1.1-amd64.deb sig OK / 20313747d65b4a36f6df15a099dbe789b8bbb31e748f1e150edd02d886f7ab5a
isolith-oep-2027.1.1-arm64.deb sig OK / 757c17f3746f52458446c6ae416bfbdbf51e1ea5af713007d59cab5b2aa99acb
SHA256SUMS                    sig OK (downloaded)
update.bundle.json            Ed25519 verified by oep-update-check -> UpToDate; hash 424d3039...
```

## 2. The published MSI contains isolith (editor) + oep-workbench + samples

MSI downloaded from the URL on the Garage Windows box (30,883,840 B, box
Get-FileHash SHA256 49294bd1... == published). 7-Zip cabinet listing:
`IsolithExeFile` (isolith.exe 61,531,467 B) + `WorkbenchCliFile`
(oep-workbench.exe 39,379,893 B) + LicenseTxt + 5 sample-document files.
Extracted from the downloaded MSI and executed on the box:
`isolith.exe --version` -> `Isolith 2027.1.1`, `oep-workbench.exe --version`
-> `oep-workbench 2027.1.1`.

## 3. The published x86_64 AppImage contains editor + CLI + .desktop + icon

AppImage downloaded from the URL on the Garage x86_64 Linux VM and extracted:
`usr/bin/isolith` + `usr/bin/oep-workbench` present; `isolith.desktop` has
`StartupWMClass=Isolith 2027.1.1`; hicolor 64/128/256/512 icons present;
embedded binaries report `Isolith 2027.1.1` / `oep-workbench 2027.1.1`.

## 4. Fresh install from the published URL: window opens, sample loads, clean close

On the Garage Windows box (192.168.0.43, interactive console session):
- downloaded the published MSI from the URL, SHA256 matched (49294bd1...)
- `msiexec /i isolith-2027.1.1-x86_64.msi /qn` -> exit 0
- installed: C:\Program Files\Isolith\isolith.exe + bin\oep-workbench.exe +
  Start-menu Programs\Isolith\Isolith.lnk + ARP "Isolith"
- launched the editor from the Start-menu shortcut with mouse-only SendInput
  (scheduled task /IT, interactive token):
  - window_found=True title=Isolith - Untitled *
  - clicked "Open the sample part" at client (480,181)
  - title_after_click=Isolith - bracket   (sample document loaded)
  - isolith_running_after_close=False     (clean close)
- Screenshots (in this dir /shots): 01-launched-editor.png,
  02-bracket-loaded.png (3D bracket solid in viewport, model tree
  "bracket 1 body 5 features", status "bracket | 0 selected | drafting · 1
  sheet", Welcome dialog gone).
- Box returned to baseline: msiexec /x <ProductCode> /qn exit 0, Program Files
  clean, ARP count 0.

## 5. Platform claims checker passes against the published matrix

- docs-site/downloads.json release = 2027.1.1; 5 desktop assets + update feed
- docs-site/site.json current_release = 2027.1.1; distribution_claims = the 5
  claimed platform/arch triples with the exact artifact names
- scripts/check-platform-claims.py: PASS (5 claimed platform/arch, 5 assets)
- tests/test_platform_claims.py: 5 passed
- scripts/site-build.py air-gap check: PASS

## Honest kernel position (as requested)

The packaged editor runs kernel-OFF: it links no Open CASCADE and performs no
solid-modelling operations. What it does: view/orbit/annotate/save through the
local PDM (bracket sample loads, drawing sheet present). No solid-modelling
claim is made on the download page, the release notes, or here.
