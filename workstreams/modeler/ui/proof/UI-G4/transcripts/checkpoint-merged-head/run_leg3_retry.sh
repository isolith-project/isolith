#!/usr/bin/env bash
# UI-G4 leg 3 retry runner, exactly the G3 wave-close pattern: run
# `cargo test --workspace -j 1`, retry up to 5 attempts, preserve each flake
# attempt with a distinct filename, keep the clean run as the transcript.
set -u
cd /home/r1a/isolith-main/.worktrees/ui-g4
T=workstreams/modeler/ui/proof/UI-G4/transcripts/checkpoint-merged-head
{
  echo "# cargo test --workspace -j 1 (leg 3), G3 wave-close retry pattern"
  echo "# the documented egui_kittest exit-time SIGSEGV teardown flake is retried on this host;"
  echo "# every non-clean attempt is preserved verbatim as 03-test-workspace-attemptN-flake.txt."
  echo "# rustc: $(rustc --version) | cargo: $(cargo --version)"
} > "$T"/00-leg3-banner.txt 2>&1

clean_rc=1
for attempt in 1 2 3 4 5; do
  echo "=== attempt $attempt ==="
  cargo test --workspace -j 1 > "$T/03-test-workspace-attempt${attempt}-run.txt" 2>&1
  rc=$?
  echo "attempt $attempt rc=$rc"
  if [ "$rc" -eq 0 ]; then
    clean_rc=0
    cp "$T/03-test-workspace-attempt${attempt}-run.txt" "$T/03-test-workspace.txt"
    echo "CLEAN_ATTEMPT=$attempt" >> "$T/03-test-workspace.txt"
    echo "LEG3_TEST_RC=0" >> "$T/03-test-workspace.txt"
    break
  else
    cp "$T/03-test-workspace-attempt${attempt}-run.txt" "$T/03-test-workspace-attempt${attempt}-flake.txt"
  fi
done
if [ "$clean_rc" -ne 0 ]; then
  echo "LEG3_TEST_RC=1" > "$T/03-test-workspace.txt"
  echo "ALL 5 ATTEMPTS FLAKED" >> "$T/03-test-workspace.txt"
fi
echo "LEG3_CLEAN_ATTEMPT_DONE rc=$clean_rc"
