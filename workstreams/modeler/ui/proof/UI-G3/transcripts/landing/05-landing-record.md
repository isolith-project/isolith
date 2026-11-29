# UI-G3 LANDING RECORD 2026-11-29T03:05:30-08:00

Card: UI-G3 UI-AUTOSAVE (bounded autosave, crash recovery, dirty-close guard).

Feature branch: `ui/g3-autosave`, tip `d5df6fd`
(wave head `a4a379c` was the branch point; commits a6b16a9, a7a6e5d, ab99e36,
40b60cd, b9b6e45, d5df6fd).

Sequence (transcripts 00..04):

1. `git push github ui/g3-autosave:ui/g3-autosave` -> new branch, rc 0.
2. `git switch -c merge-UI-G3 github/wave/ui-g`
3. `git merge --no-ff ui/g3-autosave` -> merge `5b1ed25`
   (parents `a4a379c` wave/ui-g + `d5df6fd` feature tip; the merge also
   carries the date-only regeneration of `docs/proof/licensing-check.json`
   from the licensing gate leg, allowlist unchanged at 535 deps).
4. Verifications: feature tip `d5df6fd` IS an ancestor of the merge head;
   `github/wave/ui-g` IS an ancestor of the merge head; local `github/main`
   ref `50802f2` untouched.
5. `git push github HEAD:wave/ui-g` -> `a4a379c..5b1ed25`, rc 0.

Remote read-back (git ls-remote github):

    refs/heads/main    50802f2ee9f9578da219db5034a107bbc93e84b8  (UNTouched)
    refs/heads/wave/ui-g 5b1ed2517bdeb48ef014bb0f35412d6f57c68ea2  (== local merge head)

`main` was never merged to. This landing record is committed onto
`wave/ui-g` on top of the merge commit, exactly as UI-G2's landing record
(`a4a379c`) was.
