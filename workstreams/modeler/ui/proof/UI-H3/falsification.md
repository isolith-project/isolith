UI-H3 UI-TOOLBAR: deliberate falsification of the reset/default guard
=====================================================================

Purpose (acceptance leg): hand-edit the default list in a scratch copy and
show the reset test fails, then revert. This is how the card proves "reset
restores the SHIPPED default exactly" enforces anything rather than asserting
a copy of itself.

Method
------
A detached scratch worktree was created from the committed feature head
4973033 (no uncommitted work). Exactly one spot in the single default
definition, `crates/oep-app/src/panels/toolbar.rs`:

    pub const DEFAULT_TOOLBAR: &[&str] =
        &["undo", "redo", "sk:solve", "view:frame", "search", "save"];

was changed so the last entry names an UNREGISTERED command ("save" ->
"boguscommand"). Nothing in `tests/toolbar.rs`, `settings.rs` or the rest of
the tree was touched. `cargo test -p oep-app --test toolbar` was run against
the scratch.

Result (FAIL proven)
--------------------
The guard fires. The structural test rejects the broken default entry and the
reset byte-diff test fails because Reset refuses to persist a default that
names an unregistered command - the arrangement stays customised rather than
silently becoming the wrong default:

  test default_is_one_definition_of_only_registered_commands ... FAILED
    default toolbar entry "boguscommand" must be a registered command

  test reset_restores_the_shipped_default_byte_for_byte ... FAILED
    reset result must equal the freshly generated default byte for byte
      reset  : "commands=undo,redo,sk:solve,view:frame,search\n"
      default: "commands=undo,redo,sk:solve,view:frame,search,boguscommand\n"

(The related interactive tests also fail because every test derives from the
same single default, which is itself proof that there is one definition, not a
copy embedded in the tests.) The two named tests are the card's reset leg:
with a drifted default, the anti-drift test rejects it and the reset test
refuses the wrong default rather than installing it.

  test result: FAILED. 182 passed; 5 failed (toolbar suite)

Revert
------
`git worktree remove --force` on the scratch worktree (no branch was created;
the working tree was already clean of the single-line edit). The committed
feature head is unchanged; the committed feature tree was verified clean:
`grep 'DEFAULT_TOOLBAR'` shows only the shipped six canonical names.
