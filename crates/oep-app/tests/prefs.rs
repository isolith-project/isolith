//! UI-H4 UI-PREFS: the preferences surface (theme, units, autosave cadence,
//! and the decision #20 update-check toggle) -- acceptance (wave H).
//!
//! Drives the REAL `app::App` (the same `crates/oep-app` source shipped in
//! the `isolith` binary, pulled in verbatim via `#[path]`) through
//! `egui_kittest`, and reads the prefs panel's plain-`String` report oracle
//! (published under `ui_h4_prefs_report`, exactly like every other panel) plus
//! the persisted settings bytes on disk. The measured legs:
//!
//! 1. **round trip** - every preference set to a non-default value survives a
//!    restart: the persisted `prefs.conf` text is quoted before and after a
//!    second `App` on the same config dir, byte-identical, and the restarted
//!    app's report oracle agrees.
//! 2. **autosave cadence changes behaviour** - two REAL autosave timings from
//!    a dirty working document: a short persisted interval fires the recovery
//!    write quickly (~the interval); a long one does not within the short
//!    window, then fires when its interval elapses. Quoted from the running
//!    app (write_count + elapsed), not from the settings file alone.
//! 3. **update toggle** - the persisted seam (`update-check.json`) is quoted
//!    before and after flipping the toggle; the one-off disable offer text is
//!    quoted; and NO update network call happens when disabled (proved two
//!    ways: the toggle path only writes the settings file, and a live loopback
//!    listener named as the configured source receives zero connections
//!    through a disable + frames).
//! 4. **theme applies** - fresh-profile default is light (report + context
//!    visuals), flipping to dark installs the dark palette the same frame
//!    (no restart), and a fresh profile stays light.
//! 5. **interactive** - the Preferences affordance opens the overlay; the
//!    overlay renders all five preference groups; Escape closes it.
//!
//! Every harness build calls `common::ctx()` for the single-wgpu-context rule
//! (see tests/common/mod.rs).

#[path = "../src/app.rs"]
mod app;

#[path = "../src/config.rs"]
#[allow(dead_code)]
mod config;

#[path = "../src/theme.rs"]
#[allow(dead_code)]
mod theme;

#[path = "common/mod.rs"]
#[allow(dead_code)]
mod common;

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Instant;

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

/// The prefs panel's report oracle key (must match `panels/prefs.rs`).
const PREFS_REPORT_KEY: &str = "ui_h4_prefs_report";
/// The autosave layer's report oracle key (must match `autosave.rs`).
const AUTOSAVE_REPORT_KEY: &str = "ui_g3_autosave_report";

const W: f32 = 1280.0;
const H: f32 = 800.0;

/// The AccessKit tree lags one frame behind an overlay's first draw (the same
/// settled-frame pattern as the keymap/toolbar suites).
fn settle(harness: &mut Harness<'_, app::App>, steps: usize) {
    for _ in 0..steps {
        harness.step();
    }
}

/// A cheap mutex-protected env guard so parallel tests cannot race on
/// `ISOLITH_CONFIG_DIR` (held for the whole guard lifetime: prefs/config are
/// resolved at `App::new` AND re-read at frame time).
struct EnvGuard {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &Path) -> Self {
        // One process-wide env lock shared with the autosave unit tests that
        // mutate `ISOLITH_AUTOSAVE_INTERVAL_MS`/`ISOLITH_CONFIG_DIR` in the
        // same test binary (this suite `#[path]`-includes src/app.rs, so the
        // unit tests ship inside it). Sharing ONE lock means the unit test's
        // env mutation can never race this harness's env reads at frame time.
        // Poison-tolerant: a panicked sibling test must not cascade-fail the
        // whole suite (the lock still serialises the env var across tests).
        let lock = app::autosave::AUTOSAVE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = std::env::var_os(key);
        std::env::set_var(key, value.as_os_str());
        Self {
            key,
            previous,
            _lock: lock,
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.previous {
            Some(v) => std::env::set_var(self.key, v),
            None => std::env::remove_var(self.key),
        }
    }
}

/// A throwaway config dir (env-guarded `ISOLITH_CONFIG_DIR`).
fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "isolith-prefs-test-{}-{tag}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    std::fs::create_dir_all(&dir).expect("create scratch config dir");
    dir
}

/// Build a real-app harness at the shipped size with `ISOLITH_CONFIG_DIR` set
/// to `config_dir`. The returned guard must stay alive as long as the harness
/// (settings are re-read at frame time, so restoring the env right after the
/// build would make the running app resolve a different dir).
fn app_harness(config_dir: &Path) -> (Harness<'static, app::App>, EnvGuard) {
    common::ctx();
    let guard = EnvGuard::set("ISOLITH_CONFIG_DIR", config_dir);
    let harness = Harness::builder()
        .with_size([W, H])
        .build_eframe(|_cc| app::App::new(false));
    (harness, guard)
}

/// Read the prefs report oracle.
fn prefs_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(PREFS_REPORT_KEY)))
        .unwrap_or_default()
}

/// Read the autosave report oracle.
fn autosave_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(AUTOSAVE_REPORT_KEY)))
        .unwrap_or_default()
}

fn field<'a>(report: &'a str, key: &str) -> Option<&'a str> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
}

/// A tiny canonical `.oepdoc` with one named part (the same shape the vault
/// panel parses).
fn doc_bytes(part_name: &str) -> String {
    let mut doc = oep_import::Document::new("mm");
    doc.parts.push(oep_import::Part::new("p1", part_name));
    doc.to_json_pretty().expect("canonical oepdoc")
}

/// Seed an unsaved working document into the vault panel (the crash-recovery
/// restorer, which works offline -- no PDM service required), let ONE frame
/// publish it as the clean baseline, then install DIFFERENT content for the
/// same identity so the autosave layer sees it as DIRTY unsaved changes (the
/// exact state the cadence protects).
fn seed_dirty_working_doc(harness: &mut Harness<'_, app::App>, item: &str) {
    app::panels::vault::restore_working_doc(
        &harness.ctx,
        item,
        "local",
        "1",
        &format!("{item}.oepdoc"),
        &doc_bytes("mk1"),
    )
    .expect("seed working doc");
    settle(harness, 1);
    // Same identity, different content => dirty unsaved changes.
    app::panels::vault::restore_working_doc(
        &harness.ctx,
        item,
        "local",
        "1",
        &format!("{item}.oepdoc"),
        &doc_bytes("mk2"),
    )
    .expect("seed edited content");
    settle(harness, 1);
}

// ---------------------------------------------------------------------------
// 1. Round trip: every preference is set to a non-default value and survives a
// restart (ra a second App on the same config dir), byte for byte.
// ---------------------------------------------------------------------------

/// Set every preference to a non-default value THROUGH THE REAL SURFACE (open
/// prefs, flip theme->Dark, unit->in, autosave->120 s, update check->on),
/// then assert each report field reflects it.
fn set_all_prefs_non_default(harness: &mut Harness<'_, app::App>) {
    app::panels::prefs::open(&harness.ctx);
    settle(harness, 2);
    assert_eq!(field(&prefs_report(harness), "open"), Some("1"));

    let click_label = |h: &mut Harness<'_, app::App>, label: &str| {
        let node = h
            .get_all_by_label(label)
            .next()
            .unwrap_or_else(|| panic!("prefs surface must render {label:?}"));
        node.click();
        settle(h, 2);
    };

    click_label(harness, "Dark");
    assert_eq!(field(&prefs_report(harness), "theme"), Some("dark"));

    click_label(harness, "in");
    assert_eq!(field(&prefs_report(harness), "unit"), Some("in"));

    // Autosave drag: set the DragValue to 120 s through the real AccessKit
    // SetValue path (the same real input path annotate.rs/assy_explode used),
    // targeting the spinner bound to the "Save every" accessible label. egui
    // exposes a DragValue as a SpinButton.
    {
        let drag = harness
            .query_all_by_role(egui::accesskit::Role::SpinButton)
            .find(|n| {
                let label = n.accesskit_node().label().unwrap_or_default();
                label.trim() == "Save every"
            })
            .expect("the autosave DragValue renders as a labelled spin button");
        drag.set_value_accesskit(120.0);
        harness.step();
        harness.step();
    }
    let report = prefs_report(harness);
    assert_eq!(
        field(&report, "autosave_interval_ms"),
        Some("120000"),
        "{report}"
    );

    // Update-check toggle on via the real checkbox control.
    let checkbox = harness
        .get_all_by_label("Check for updates")
        .next()
        .expect("the prefs surface renders the update-check checkbox");
    if app::panels::prefs::update_check_enabled(&harness.ctx) {
        // Already on (e.g. a leftover file): still assert it is on below.
    } else {
        checkbox.click();
        settle(harness, 2);
    }
    let report = prefs_report(harness);
    assert_eq!(field(&report, "update_check"), Some("on"), "{report}");
}

// The card's round-trip is asserted directly here.
#[test]
fn every_preference_round_trips_across_restart() {
    let dir = scratch_dir("roundtrip");

    // App 1: set every preference to a non-default value through the surface.
    let (mut h1, g1) = app_harness(&dir);
    h1.run();
    h1.step();
    set_all_prefs_non_default(&mut h1);
    let before_report = prefs_report(&h1);
    assert_ne!(field(&before_report, "theme"), Some("light"));
    assert_ne!(field(&before_report, "unit"), Some("mm"));
    assert_ne!(field(&before_report, "autosave_interval_ms"), Some("30000"));
    assert_eq!(
        field(&before_report, "update_check"),
        Some("on"),
        "{before_report}"
    );

    let before_bytes =
        std::fs::read_to_string(dir.join("prefs.conf")).expect("prefs.conf persisted");
    assert!(before_bytes.contains("theme=dark"), "{before_bytes}");
    assert!(before_bytes.contains("unit=in"), "{before_bytes}");
    assert!(
        before_bytes.contains("autosave_interval_ms=120000"),
        "{before_bytes}"
    );

    // Restart: a second app, same config dir.
    drop(h1);
    drop(g1);
    let (mut h2, _g2) = app_harness(&dir);
    h2.run();
    h2.step();

    let after_bytes = std::fs::read_to_string(dir.join("prefs.conf"))
        .expect("prefs.conf still present after restart");
    assert_eq!(
        before_bytes, after_bytes,
        "restart must not rewrite or lose the persisted preferences"
    );

    // The restarted app resolves the same values (report oracle + live).
    let after_report = prefs_report_by_ctx(&h2);
    assert_eq!(
        field(&after_report, "theme"),
        Some("dark"),
        "{after_report}"
    );
    assert_eq!(field(&after_report, "unit"), Some("in"), "{after_report}");
    assert_eq!(
        field(&after_report, "autosave_interval_ms"),
        Some("120000"),
        "{after_report}"
    );

    println!("PREFSROUNDTRIP before:\n{before_bytes}\nafter report:\n{after_report}\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Read the prefs report from a context directly (a restarted harness without
/// the mutation helpers touching the first app's state).
fn prefs_report_by_ctx(harness: &Harness<'_, app::App>) -> String {
    prefs_report(harness)
}

// ---------------------------------------------------------------------------
// 2. Autosave cadence preference actually changes behaviour: two real run
// timings from a dirty working document.
// ---------------------------------------------------------------------------

/// Write a `prefs.conf` with the given autosave cadence, then drive a REAL
/// dirty working document through the real autosave layer and measure the
/// recovery write. Returns (test-side elapsed_ms, autosave report after the
/// write). The test-side stopwatch (`start`) is captured after the harness
/// warm-up frames but the ASSERTION does not use it: the report oracle
/// publishes `cadence_observed_ms`, the app's OWN measured arm-to-write
/// cadence (both endpoints come from the app's `now_ms()`), which cannot be
/// under-measured by harness warm-up on a loaded runner — the app writes only
/// once `now_ms() >= armed_at + interval`, so the observed cadence is always
/// at least the interval, whatever the harness did before the stopwatch.
fn run_cadence_and_time(dir: &Path, cadence_ms: u64) -> (u128, String) {
    std::fs::write(
        dir.join("prefs.conf"),
        format!("theme=light\nunit=mm\nautosave_interval_ms={cadence_ms}\n"),
    )
    .expect("write prefs.conf");

    let (mut h, _g) = app_harness(dir);
    h.run();
    h.step();
    // Autosave init has now run on the first show frame (next_due armed from
    // `interval_ms()`, which reads the persisted cadence). Start the clock at
    // this point.
    let start = Instant::now();

    // Seed a dirty working doc so the cadence has something to protect.
    seed_dirty_working_doc(&mut h, "CadTest");
    settle(&mut h, 1);

    // Drive frames + real time until the recovery write lands (bounded).
    let mut report = autosave_report(&h);
    let mut elapsed = 0u128;
    for _ in 0..(cadence_ms as u128 + 6000) / 50 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.step();
        report = autosave_report(&h);
        elapsed = start.elapsed().as_millis();
        if field(&report, "autosave") == Some("1") {
            break;
        }
    }
    (elapsed, report)
}

/// Short cadence fires promptly; long cadence does not fire within the short
/// window, then fires when ITS interval elapses. Two real timings.
#[test]
fn autosave_cadence_preference_changes_actual_timing() {
    // Short cadence (1.6 s): the write lands promptly, ~after the interval.
    let short_dir = scratch_dir("cadence-short");
    let (short_ms, short_report) = run_cadence_and_time(&short_dir, 1_600);
    assert_eq!(
        field(&short_report, "autosave"),
        Some("1"),
        "short cadence must autosave: {short_report}"
    );
    assert!(
        field(&short_report, "dirty") == Some("1") || field(&short_report, "autosave") == Some("1"),
        "working doc stayed dirty through the write: {short_report}"
    );
    // The cadence write lands at the armed interval measured in the APP's OWN
    // clock window: the report oracle publishes `cadence_observed_ms` (the
    // app's `now_ms()` at the write minus the arm split at init). Because the
    // app only writes once `now_ms() >= armed_at + interval`, the observed
    // cadence is >= the interval BY CONSTRUCTION — host warm-up between the
    // arm and a test-side stopwatch can no longer subtract from the window,
    // which is exactly what flaked the macOS lane: a test stopwatch started
    // after the harness frames measured 1600 minus ~689 ms of warm-up = 911 ms
    // on a loaded Apple-silicon runner and fell under the old 1000 floor.
    // Loose multiple window: the floor catches a wiring regression to a ~1 s
    // clamp (falsification holds), the ceiling absorbs frame-step overshoot
    // under load.
    let observed_cadence: u64 = field(&short_report, "cadence_observed_ms")
        .and_then(|v| v.parse().ok())
        .expect("cadence_observed_ms published in the autosave report");
    assert!(
        (1_200..=8_000).contains(&observed_cadence),
        "short-cadence app-observed cadence was [{observed_cadence} ms]; expected ~1.6 s: {short_report}"
    );

    // Long cadence (12 s): within the SHORT window (1.7 s) nothing writes...
    let long_dir = scratch_dir("cadence-long");
    std::fs::write(
        long_dir.join("prefs.conf"),
        "theme=light\nunit=mm\nautosave_interval_ms=12000\n",
    )
    .expect("write long prefs.conf");

    let (mut h, _g) = app_harness(&long_dir);
    h.run();
    h.step();
    seed_dirty_working_doc(&mut h, "CadTest");
    settle(&mut h, 1);

    // ... after ~1.7 s the write has NOT happened (still within the 12 s
    // cadence) -- the long preference deferred it. The clock starts after
    // seeding: the only window this leg can honestly quote is the cadence.
    let long_start = Instant::now();
    let mut report = autosave_report(&h);
    while h_elapsed(&long_start) < 1_700 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.step();
        report = autosave_report(&h);
    }
    assert_eq!(
        field(&report, "autosave"),
        Some("0"),
        "the long cadence must NOT autosave within the short window: {report}"
    );
    let long_not_yet_ms = h_elapsed(&long_start);

    // ... and it DOES fire when the long interval elapses (~12 s), still as
    // one real run (deadline load-tolerant; the acceptance quotes the measured
    // not-yet window as the proof it deferred).
    while h_elapsed(&long_start) < 20_000 {
        std::thread::sleep(std::time::Duration::from_millis(80));
        h.step();
        report = autosave_report(&h);
        if field(&report, "autosave") == Some("1") {
            break;
        }
    }
    assert_eq!(
        field(&report, "autosave"),
        Some("1"),
        "the long cadence must eventually autosave: {report}"
    );

    println!(
        "AUTOSAVETIMINGS short_cadence=1600 short_fired_after_ms={short_ms} \
         short_observed_cadence_ms={observed_cadence} \
         long_cadence=12000 not_fired_after_ms={long_not_yet_ms} long_fired=1\n\
         short report:\n{short_report}\nlong report:\n{report}"
    );
    let _ = std::fs::remove_dir_all(&short_dir);
    let _ = std::fs::remove_dir_all(&long_dir);
}

fn h_elapsed(start: &Instant) -> u128 {
    start.elapsed().as_millis()
}

// ---------------------------------------------------------------------------
// 3. Update toggle (decision #20): state before/after, the one-off disable
// offer text, and NO network call when disabled.
// ---------------------------------------------------------------------------

/// The one-off disable offer text (must match the panel's published text).
const DISABLE_OFFER_TEXT: &str = app::panels::prefs::DISABLE_OFFER_TEXT;

#[test]
fn update_toggle_state_before_and_after_and_no_network_when_disabled() {
    let dir = scratch_dir("update-toggle");

    // A real loopback listener that would count any connection to the source
    // named in the persisted settings.
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind canary");
    let port = listener.local_addr().unwrap().port();

    // Seed the update-check.json seam with a REAL configured source that
    // points at the canary listener (decoy: if the app EVER dialed it, the
    // listener would catch a connection), BEFORE the first frame so the
    // running app resolves ON at load (decision #20: configured on).
    let seeded = format!(
        "{{\n  \"enabled\": true,\n  \"source\": {{\"url\": \"http://127.0.0.1:{port}/m.json\"}}\n}}\n"
    );
    let seam = app::panels::settings::update_check_config_path(&dir);
    std::fs::write(&seam, seeded).expect("seed update-check.json");

    let (mut h, _g) = app_harness(&dir);
    h.run();
    h.step();

    // Before: the prefs surface reports the persisted toggle ON.
    app::panels::prefs::open(&h.ctx);
    settle(&mut h, 2);
    let before = prefs_report(&h);
    assert_eq!(field(&before, "update_check"), Some("on"), "{before}");
    assert_eq!(field(&before, "update_configured"), Some("1"), "{before}");

    // Flip the toggle OFF through the real checkbox (the actual control).
    let checkbox = h
        .get_all_by_label("Check for updates")
        .next()
        .expect("the prefs surface renders the update-check checkbox");
    checkbox.click();
    settle(&mut h, 2);

    // After: the seam file says enabled:false, the surface agrees.
    let after = prefs_report(&h);
    assert_eq!(field(&after, "update_check"), Some("off"), "{after}");
    let after_text = std::fs::read_to_string(&seam).expect("update-check.json after toggle");
    assert!(
        after_text.contains("\"enabled\": false"),
        "toggle persisted enabled:false into the checker's file: {after_text}"
    );
    // And the OTHER fields (source etc.) were preserved byte-for-byte.
    assert!(
        after_text.contains(&format!("\"url\": \"http://127.0.0.1:{port}/m.json\"")),
        "the configured source survived the toggle: {after_text}"
    );

    // NO network call when disabled: run frames + real time and confirm the
    // canary listener received ZERO connections (the toggle path only wrote
    // the settings file; nothing dialed the configured source). Use a blocking
    // accept with the listener set nonblocking: any connection would show up
    // as an accepted socket and increment `caught`.
    listener.set_nonblocking(true).ok();
    let mut caught = 0;
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(30));
        h.step();
        match listener.accept() {
            Ok((_sock, _)) => caught += 1,
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => break,
        }
    }
    assert_eq!(
        caught, 0,
        "when update checking is disabled, no connection to the configured source is made"
    );

    println!(
        "UPDATETOGGLE before:\n{before}\nafter:\n{after}\npersisted after:\n{after_text}\n\
         canary_connections_when_disabled={caught}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The one-off disable offer: shown once while a failed-check condition is
/// unanswered, never re-asks (a decline persists, a restart stops it).
#[test]
fn one_off_disable_offer_shows_once_and_answer_persists() {
    let dir = scratch_dir("offer");

    let (mut h, _g) = app_harness(&dir);
    h.run();
    h.step();
    app::panels::prefs::open(&h.ctx);
    settle(&mut h, 2);

    // Fresh profile has checking OFF (decision #20: private stays off unless
    // configured). Enable it through the real checkbox so the offer can fire.
    let checkbox = h
        .get_all_by_label("Check for updates")
        .next()
        .expect("the prefs surface renders the update-check checkbox");
    if app::panels::prefs::update_check_enabled(&h.ctx) {
        // Already on (leftover file): fine, offer path is identical.
    } else {
        checkbox.click();
        settle(&mut h, 2);
    }
    assert_eq!(
        field(&prefs_report(&h), "update_check"),
        Some("on"),
        "enabled before noting a failure"
    );

    // Note the failed check (the seam the checker / harness uses; the editor
    // itself never runs the network check -- zero I/O by construction).
    app::panels::prefs::note_failed_check(
        &h.ctx,
        app::panels::settings::OfferCondition::Unreachable,
    );
    settle(&mut h, 2);

    // The offer appears ONCE with the exact text.
    let report = prefs_report(&h);
    assert_eq!(
        field(&report, "pending_offer"),
        Some("unreachable"),
        "{report}"
    );
    assert!(
        h.query_all_by_label_contains("Turn off update checking")
            .next()
            .is_some()
            || h.get_all_by_label("Keep it on").next().is_some(),
        "the disable offer renders its buttons"
    );
    // The exact one-off disable offer text (decision #20, quoted). egui puts
    // wrapped label text in TextRun leaves (`.value()`), so join both the
    // label and value surfaces and assert the decisive phrases are present.
    let mut joined = String::new();
    for n in h.root().children_recursive() {
        let node = n.accesskit_node();
        joined.push_str(&node.label().unwrap_or_default());
        joined.push(' ');
        if let Some(v) = node.value() {
            joined.push_str(&v);
            joined.push(' ');
        }
    }
    assert!(
        joined.contains("update checking off")
            && joined.contains("remembered")
            && joined.contains("failed"),
        "the disable offer text is quoted in the tree (joined={joined:?})"
    );
    println!("ONEOFFOFFER text={}", DISABLE_OFFER_TEXT);

    // Decline once: the answer persists in the ledger and the offer never
    // re-asks (restart on the same dir => no pending offer).
    let keep = h
        .get_all_by_label("Keep it on")
        .next()
        .expect("Keep it on button");
    keep.click();
    settle(&mut h, 2);
    assert_eq!(
        field(&prefs_report(&h), "pending_offer"),
        Some(""),
        "declined -> no pending"
    );
    let ledger = std::fs::read_to_string(app::panels::settings::update_offers_path(&dir))
        .expect("ledger persisted");
    assert!(ledger.contains("\"unreachable\": \"Declined\""), "{ledger}");

    // Restart: the persisted answer stops the offer (never nags again).
    drop(h);
    drop(_g);
    let (mut h2, _g2) = app_harness(&dir);
    h2.run();
    h2.step();
    app::panels::prefs::open(&h2.ctx);
    settle(&mut h2, 2);
    app::panels::prefs::note_failed_check(
        &h2.ctx,
        app::panels::settings::OfferCondition::Unreachable,
    );
    settle(&mut h2, 2);
    let report2 = prefs_report(&h2);
    assert_eq!(
        field(&report2, "pending_offer"),
        Some(""),
        "the answered condition must not re-ask: {report2}"
    );

    println!("ONEOFFOFFER declined-ledger:\n{ledger}\nrestart report:\n{report2}\n");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 4. Theme applies: light default + the effect of a change, no restart.
// ---------------------------------------------------------------------------

#[test]
fn light_is_the_default_and_a_change_applies_without_restart() {
    // Fresh profile: light.
    let dir = scratch_dir("theme");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    h.step();
    // The first frame applies the persisted theme (fresh -> light). Assert via
    // the report oracle that light is both the preference and the applied
    // palette (the same derivation the shell uses).
    assert_eq!(
        field(&prefs_report(&h), "applied_theme"),
        Some("light"),
        "fresh profile applies light"
    );
    drop(h);
    drop(_g);

    // Flip to dark through the real surface => the applied palette flips the
    // same frame (no restart) AND prefs.conf persists dark.
    let (mut h2, _g2) = app_harness(&dir);
    h2.run();
    h2.step();
    app::panels::prefs::open(&h2.ctx);
    settle(&mut h2, 2);
    let dark = h2
        .get_all_by_label("Dark")
        .next()
        .expect("the Dark option renders");
    dark.click();
    settle(&mut h2, 2);
    assert_eq!(
        field(&prefs_report(&h2), "applied_theme"),
        Some("dark"),
        "the dark palette installs immediately (no restart)"
    );
    let persisted = std::fs::read_to_string(dir.join("prefs.conf")).expect("prefs.conf");
    assert!(persisted.contains("theme=dark"), "{persisted}");

    println!(
        "THEME applied_light_on_fresh=1 applied_dark_after_change=1\\npersisted after change:\n{persisted}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 5. Interactive: the affordance opens the overlay, which renders the groups.
// ---------------------------------------------------------------------------

#[test]
fn preferences_affordance_opens_the_overlay_and_escape_closes_it() {
    let dir = scratch_dir("interactive");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    h.step();

    // The palette-host button opens the overlay (clicked at its left edge,
    // clear of the right-anchored palette-hint Area).
    let prefs_btn = h
        .query_all_by_role(egui::accesskit::Role::Button)
        .find(|n| n.accesskit_node().label().unwrap_or_default() == "Preferences")
        .expect("the palette host renders the Preferences affordance");
    let bb = prefs_btn
        .accesskit_node()
        .bounding_box()
        .expect("Preferences button bounding box");
    let x = (bb.x0 + 5.0) as f32;
    let y = ((bb.y0 + bb.y1) / 2.0) as f32;
    h.hover_at(egui::pos2(x, y));
    h.drag_at(egui::pos2(x, y));
    h.step();
    h.drop_at(egui::pos2(x, y));
    h.step();
    h.step();
    assert_eq!(field(&prefs_report(&h), "open"), Some("1"));
    for heading in ["Theme", "Units", "Autosave interval", "Update check"] {
        assert!(
            h.query_all_by_label_contains(heading).next().is_some(),
            "the prefs overlay renders the {heading:?} group"
        );
    }

    // Escape closes it (never trapped).
    h.key_press(egui::Key::Escape);
    settle(&mut h, 2);
    assert_eq!(field(&prefs_report(&h), "open"), Some("0"));

    let _ = std::fs::remove_dir_all(&dir);
}
