# Isolith 2027.1.0 GA Windows MSI - clean-machine smoke (issue #59)

Machine: Garage box 192.168.0.43 (Windows 11 Pro 22000, i7-9700K, RTX 2070, 15.9 GB RAM).
Artifact: isolith-oep-workbench-x86_64-pc-windows-gnu-2027.1.0.msi (8,718,848 bytes, SHA-256 45ea439e...5057).
Never run Isolith before this install (verified clean: no Program Files dir, no ARP entry, no AppData).
SOLO-BOOTSTRAP had NOT merged when this run picked the card up, so this is the current release MSI only.

Driving method: the app was driven from the real interactive console session (scheduled task /IT) using
synthetic mouse input only (SendInput move/click/drag); no keyboard and no shell were used to operate the
installed artifact.

## 1. Download + hash verification (on the box, like a customer)
- MSI downloaded from https://github.com/isolith-project/isolith/releases/download/v2027.1.0/... on the box itself (8.12 s).
- SHA256 (box Get-FileHash)  = 45ea439ee01a52a338c990c5fd2df68c6b16ac440d969be308f47f3a58bd5057
- SHA256 in release SHA256SUMS = 45ea439e... (MATCH)
- SHA256 pinned in issue #59    = 45ea439e... (MATCH)
- Size 8,718,848 bytes (issue calls for 8,718,848). Authenticode: NotSigned (as documented).

## 2. SmartScreen + install
- Mark-of-the-Web (ZoneId=3) added as a browser download would set it. Double-clicking the MSI in Explorer:
  SmartScreen 'Windows protected your PC' blue dialog appears (expected: unsigned). Clicked More info ->
  Run anyway (all mouse). MSI install wizard: 'Please wait while Windows configures Isolith OEP oep-workbench'.
- No UAC consent dialog was observed. NOTE: this box is an admin with ConsentPromptBehaviorAdmin=0 ('elevate
  without prompting'), and UAC secure-desktop dialogs are not capturable by screen copy anyway. Recorded in
  evidence/uac.txt; a default-user install may show a UAC prompt.
- MsiInstaller events: 1040 begin 23:24:44, 1033/11707 success 23:24:50 (status 0). Install ~6 s of
  configuration after Run anyway; ~2 m 4 s from double-click to Run anyway (operator pacing, not the tool).

## 3. Installed state
- Registered in ARP: DisplayName 'Isolith OEP oep-workbench', DisplayVersion 2027.1.0, ProductCode
  {6F2F3186-DB20-4EE6-9428-B61408B91DEE}. InstallLocation empty.
- Installed file: C:\Program Files (x86)\Isolith\bin\oep-workbench.exe (27,900,651 bytes).
- NO file at C:\Program Files\Isolith\isolith.exe (the committed packaging/windows/isolith.wxs recipe installs
  isolith.exe under Program Files\Isolith + a Start Menu 'Isolith' shortcut + HKLM\Software\Isolith\InstallPath).
- NO Start-menu entry anywhere (enumerated both Start Menu dirs + Get-StartApps; zero matches).
- MSI database: Directory INSTALLLOCATION=ProgramFilesFolder\Isolith, File oep-workbench.exe, NO Shortcut table,
  NO Registry table.

## 4. First launch (the step the card drives mouse-only)
- Navigated Explorer with the mouse to the installed bin, double-clicked oep-workbench.exe.
  RESULT: no window opens, no taskbar entry, no process stays alive. PE subsystem = 3 (CONSOLE), not GUI.
  Running it prints the interchange-workbench command help and exits 1 (empty invocation). It also has no
  --version flag ('unknown command').
- The shipped binary is the OEP interchange WORKBENCH COMMAND SURFACE (CLI), matching the release body:
  '2027.1 ... is not the editor GA; the interactive editor reaches GA on a later train' and 'no start-menu
  shortcut in this train'. There is NO GUI editor in the Windows MSI, so the mouse-only list (window, sample
  part, orbit, shading, theme, palette, dimension on a sheet, close) cannot be performed on this artifact.

## 5. What the shipped artifact DOES do (headless CLI drive, for completeness)
- editor:open -> sk:point:0:0, sk:point:80:50, sk:line:p0:p1, sk:constrain:length:l0:80, sk:solve:
  opened part/body/sketch, added 2 points + 1 line + 1 constraint, solved dof=3 residual 1.8e-12.
  extrude failed only because a 1-line sketch is not a closed loop (expected solver behavior, not a defect).

## 6. Uninstall + leftovers
- msiexec /x {6F2F3186-...} /qn: exit 0 (~0.2 s). C:\Program Files (x86)\Isolith removed, ARP entry removed,
  HKLM\Software\Isolith removed, no .lnk leftovers. User data: the CLI creates NO user data on a plain run
  (no AppData/vault/preferences), so the uninstall data-survival expectation (relevant to the future GUI) is
  N/A for this artifact; nothing was left behind.

## Verdict for issue #59
The mouse-only GUI acceptance CANNOT pass on the shipped 2027.1.0 Windows MSI: the artifact is the console
interchange workbench, not the interactive editor. Step 'launch' fails (no window opens). Everything after
it is untestable-by-design. Issue stays OPEN. Separate issues filed for: (A) MSI ships the CLI not the GUI,
(B) no Start-menu entry, (C) committed MSI recipe differs from the shipped MSI.
