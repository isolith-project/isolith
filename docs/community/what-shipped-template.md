# What shipped: Isolith <TRAIN> <RELEASE-OR-MONTH>

Monthly summary of what actually shipped, on which release assets, written so a
stranger can verify every claim. One post per train once it is published, and a
monthly consolidated post between releases. Post this copy into the
Announcements category on GitHub Discussions
(<https://github.com/isolith-project/isolith/discussions>).

## Rules for writing it

- Every capability claim traces to the format capability matrix
  (<docs-site/format-matrix.html>) or the scope register
  (<docs/scope-register.json>). No claim beyond what a green accepted test
  proves, ever.
- Every artifact named must exist as a published release asset on
  <https://github.com/isolith-project/isolith/releases> at the moment of
  posting. Verify with the download page and the checksums before posting.
- State what was NOT shipped in the same breath as what was, when that is the
  honest gap. A reader-only release never claims to be the editor; a patch
  release contains fixes only.
- Prefer the release body of the tag as ground truth. The GA release body is
  the changelog; never invent a changelog.
- No unverifiable claims. If you cannot link it, do not claim it.

## Template

Title: What shipped: Isolith <TRAIN> <RELEASE-OR-MONTH>

---

**<RELEASE>** shipped as general availability / patchpoint on <DATE> from frozen
commit <COMMIT> (or from <main short sha> for a pre-release train). <N> signed
release assets carry the installers with checksums to verify
(<https://github.com/isolith-project/isolith/releases/tag/<TAG>>).

- <Change 1, one line, link to the release asset or the page that proves it.>
- <Change 2.>
- <Change 3.>

**Honest limits in this release.** <What was not shipped: e.g. "not the editor
GA", "no macOS artifact", "Windows downloads are not code-signed; verify the
checksum".> Every fidelity claim traces to the
[format capability matrix](https://github.com/isolith-project/isolith/blob/main/docs-site/format-matrix.html).

**What came next.** <Next train / patchpoint status, one line. If the editor
waves landed since the last post, name them.>

---

## Checklist before posting

- [ ] Every URL resolves (check each release asset and each page link by hand).
- [ ] Every claim above is either on a linked page or in the release body.
- [ ] Checksums in the post (if quoted) match the published SHA256SUMS.
- [ ] No em dash (U+2014) anywhere in the post.
- [ ] Posted in Announcements, and the previous "what shipped" post is
      cross-linked so a stranger can read the series.
