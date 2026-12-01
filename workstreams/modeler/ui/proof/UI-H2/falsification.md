UI-H2 UI-KEYMAP: deliberate falsification of the anti-drift guard
=================================================================

Purpose (acceptance leg): change ONE binding in a scratch copy and show the
anti-drift test fails, then revert. This is how the card proves the test
enforces anything rather than asserting a copy of itself.

Method
------
A detached scratch worktree was created from the committed feature head
5e30491 (no uncommitted work). Exactly one binding row in
crates/oep-app/src/input.rs was changed: the keyboard Undo row's token
"undo" -> "undoxy" (a token that is not a registered command). Nothing in
crates/oep-app/src/panels/keymap.rs or crates/oep-app/tests/keymap.rs was
touched. `cargo test -p oep-app --test keymap` was run against the scratch.

Result (FAIL proven)
--------------------
Two anti-drift tests failed against the malformed scratch tree:

  test footer_hints_are_three_to_five_real_active_keys_and_change_per_context ... FAILED
  test overlay_is_exactly_the_active_bindings_for_every_context ... FAILED

  thread 'overlay_is_exactly_the_active_bindings_for_every_context' panicked at crates/oep-app/tests/keymap.rs:120:13:
  Viewport: listed key "X1" ("Undo") maps to token "undo" which is NOT active in this context

(The pointer-row Undo, token "undo", is now the only Undo binding whose token
still validates, while the keyboard Undo's token is "undoxy"; the derivation
surfaces both, and the guard rejects the broken one. The footer test failed
because the registry's HINT_PRIORITY "undo" name resolves to token "undo",
which the malformed table no longer binds faithfully.)

  test result: FAILED. 184 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out

The failure is at the derivation boundary (the keymap test reads the one
input table + the registry, never a copied list), which is exactly what
"drive it from the registry, not from a copy" requires: retoken one binding
and the guards fire.

Revert
------
`git checkout -- crates/oep-app/src/input.rs` restored the scratch worktree to
the clean feature head, the scratch target/ was discarded, and the worktree
was removed (`git worktree remove --force`). The committed feature head is
unchanged.
