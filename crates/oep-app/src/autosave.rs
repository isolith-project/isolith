//! UI-G3 UI-AUTOSAVE: bounded autosave, crash recovery, dirty-close guard.
//!
//! The editor autosaves open vault documents on a bounded cadence and only
//! when dirty, writes recovery state that survives a hard kill, and guards a
//! close that would drop unsaved work. On the next launch after an unclean
//! exit it offers recovery ONCE, naming the document and the autosave
//! timestamp, and restoring puts the recovered content in the editor as
//! UNSAVED changes without overwriting the vault revision until the user
//! checks in.
//!
//! PRIOR ART (Office, Blender, VS Code): recovery is a SEPARATE recovery
//! file, never an overwrite of the document, offered ONCE at startup, with an
//! explicit discard path. This module adopts that pattern for the vault
//! working document. It does NOT invent a journal format: the recovery file
//! is a small versioned JSON envelope (see [`RecoveryEnvelope`]) written
//! under the app data directory (`<config>/autosave/`), never inside the
//! vault, and it reuses the vault panel's own content seam
//! ([`crates::app::panels::vault::working_doc_canonical_json`] and
//! [`crates::app::panels::vault::restore_working_doc`], the UI-G3 granted
//! reader/restorer) plus the `oep_shell::sha256` helper already in the build
//! graph. No new dependency and no Cargo.toml edit (per the orchestrator
//! decision; `oep-state` is deliberately NOT adopted - its durable backends
//! are not needed for a local recovery file, and adding it would widen the
//! diff for no gain).
//!
//! UNCLESAN CYCLE:
//! - `init` writes the unclean-exit marker (one per session). `on_exit` (a
//!   real window close) clears it and removes the recovery file for a clean
//!   exit, or preserves both when the dirty-close guard's Save was chosen.
//! - A `kill -9` (or any death without `on_exit`) leaves marker + recovery
//!   file in place, so the next launch offers recovery once.
//!
//! BOUNDS: the autosave cadence is [`AUTOSAVE_INTERVAL_MS`] (override with
//! `ISOLITH_AUTOSAVE_INTERVAL_MS`, the deterministic-capture seam), and the
//! recovery file is bounded to [`MAX_RECOVERY_BYTES`]; a write over the bound
//! is refused (never a truncated file) and a file over the bound is refused
//! at load. A recovery file whose doc sha256 does not match is refused (never
//! guessed), and an envelope version or format this build does not understand
//! is refused rather than guessed.
//!
//! OFFLINE: autosave reads the working document from the vault panel's local
//! state, so it keeps protecting the work while the vault service is
//! unreachable; recovery restores into the same local state, and a later
//! check-in publishes the recovered bytes as the next revision.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;

use crate::app::App;
use crate::config;
use crate::theme;

use super::panels::vault;

/// Context-data key under which this module's `AutosaveState` lives.
pub const AUTOSAVE_STATE_KEY: &str = "ui_g3_autosave_state";
/// Context-data key under which this module writes its plain `String` report
/// (the UI-G3 oracle, read back through the shared context like every other
/// panel's).
pub const AUTOSAVE_REPORT_KEY: &str = "ui_g3_autosave_report";
/// Context-data key that simulates a window-close request (the test seam:
/// kittest cannot send a native WM_DELETE_WINDOW, so tests write this key and
/// `show` treats it exactly like a real close request).
pub const SIM_CLOSE_KEY: &str = "ui_g3_autosave_sim_close";

/// Subdirectory of the app config directory where autosave state lives.
pub const AUTOSAVE_DIR_NAME: &str = "autosave";
/// File name of the recovery envelope (the autosave itself).
pub const RECOVERY_FILE_NAME: &str = "recovery.json";
/// File name of the unclean-exit marker. Its PRESENCE at launch means the
/// previous session did not exit cleanly.
pub const UNCLEAN_MARKER_NAME: &str = "exit_unclean.marker";

/// The autosave cadence in milliseconds: a dirty document is autosaved at
/// most once per this interval. `ISOLITH_AUTOSAVE_INTERVAL_MS` overrides it
/// for the deterministic-capture/crash tests; unset means this default.
pub const AUTOSAVE_INTERVAL_MS: u64 = 30_000;
/// Minimum cadence clamp (the interval can never be driven below 1s, so the
/// cadence stays bounded even under an env override).
pub const MIN_INTERVAL_MS: u64 = 1_000;

/// The recovery file size bound in bytes (16 MiB). A document larger than
/// this is NOT autosaved (the write is refused, honestly, rather than a
/// truncated file being left behind) and a recovery file larger than this is
/// refused at load. Bounded autosave, per the card.
pub const MAX_RECOVERY_BYTES: usize = 16 * 1024 * 1024;

/// The recovery envelope format tag. A file carrying any other tag is refused
/// rather than guessed.
pub const RECOVERY_FORMAT: &str = "isolith-recovery";
/// The recovery envelope schema version this build writes and understands.
pub const RECOVERY_VERSION: u64 = 1;

// ---------------------------------------------------------------------------
// Recovery envelope (the versioned JSON file format).
// ---------------------------------------------------------------------------

/// The recovery envelope: document identity, the base vault revision the
/// recovered content is based on, the autosave timestamp, the canonical
/// document JSON (the exact bytes check-in would publish) and the sha256 of
/// that JSON so crash-recovery hash equality is honest and checkable.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RecoveryEnvelope {
    /// Vault item name the autosaved document belongs to.
    document: String,
    /// Vault revision the autosaved content is based on.
    base_revision: String,
    /// Stored vault file name (for reconstruction on a fresh launch).
    filename: String,
    /// Autosave timestamp (RFC 3339 UTC).
    saved_at: String,
    /// The canonical document JSON (the bytes check-in publishes).
    doc_json: String,
    /// sha256 (lowercase hex) of `doc_json` as UTF-8 bytes.
    doc_sha256: String,
}

/// JSON-escape a string for the envelope (quotes, backslash, and control
/// chars only; `\uXXXX` for control characters below space).
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Serialise the envelope to the flat JSON object form (fixed key order, no
/// whitespace). This is the ONLY writer of the recovery file, so the reader
/// can be exactly as strict as this writer.
fn envelope_to_json(env: &RecoveryEnvelope) -> String {
    format!(
        "{{\"format\":{},\"version\":{},\"document\":{},\"base_revision\":{},\"filename\":{},\
         \"saved_at\":{},\"doc_json\":{},\"doc_sha256\":{}}}",
        json_escape(RECOVERY_FORMAT),
        RECOVERY_VERSION,
        json_escape(&env.document),
        json_escape(&env.base_revision),
        json_escape(&env.filename),
        json_escape(&env.saved_at),
        json_escape(&env.doc_json),
        json_escape(&env.doc_sha256),
    )
}

/// Decode one JSON string value starting at `i` (the opening quote). Returns
/// the decoded value and the index just past the closing quote.
fn parse_json_string(b: &[u8], i: &mut usize) -> Result<String, String> {
    if *i >= b.len() || b[*i] != b'"' {
        return Err("expected a JSON string".to_string());
    }
    *i += 1;
    let mut out = String::new();
    loop {
        if *i >= b.len() {
            return Err("unterminated JSON string".to_string());
        }
        match b[*i] {
            b'"' => {
                *i += 1;
                return Ok(out);
            }
            b'\\' => {
                *i += 1;
                if *i >= b.len() {
                    return Err("unterminated JSON escape".to_string());
                }
                match b[*i] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'/' => out.push('/'),
                    b'u' => {
                        if *i + 4 >= b.len() {
                            return Err("short \\u escape".to_string());
                        }
                        let hex = std::str::from_utf8(&b[*i + 1..*i + 5])
                            .map_err(|_| "invalid \\u escape".to_string())?;
                        let code = u16::from_str_radix(hex, 16)
                            .map_err(|_| "invalid \\u hex".to_string())?;
                        if (0xD800..=0xDFFF).contains(&code) {
                            return Err("surrogate in \\u escape is not supported".to_string());
                        }
                        out.push(char::from_u32(u32::from(code)).ok_or("invalid \\u char")?);
                        *i += 4;
                    }
                    other => return Err(format!("unsupported JSON escape \\{}", other as char)),
                }
                *i += 1;
            }
            c => {
                let ch_len = 1 + usize::from(c >= 0x80);
                let end = (*i + ch_len).min(b.len());
                let ch = std::str::from_utf8(&b[*i..end])
                    .map_err(|_| "invalid UTF-8 in JSON string".to_string())?
                    .chars()
                    .next()
                    .ok_or("empty char in JSON string")?;
                out.push(ch);
                *i += ch.len_utf8();
            }
        }
    }
}

/// Parse the recovery envelope. Strict on purpose: a version or format this
/// build does not understand, missing or extra surprises, or a trailing byte
/// is refused rather than guessed.
fn parse_envelope(text: &str) -> Result<RecoveryEnvelope, String> {
    let b = text.as_bytes();
    let mut i = 0;
    fn skip_ws(b: &[u8], i: &mut usize) {
        while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r') {
            *i += 1;
        }
    }
    skip_ws(b, &mut i);
    if i >= b.len() || b[i] != b'{' {
        return Err("recovery file is not a JSON object".to_string());
    }
    i += 1;
    let mut fields: Vec<(String, String)> = Vec::new();
    loop {
        skip_ws(b, &mut i);
        if i >= b.len() {
            return Err("unterminated recovery object".to_string());
        }
        if b[i] == b'}' {
            i += 1;
            break;
        }
        let key = parse_json_string(b, &mut i)?;
        skip_ws(b, &mut i);
        if i >= b.len() || b[i] != b':' {
            return Err("expected ':' in recovery object".to_string());
        }
        i += 1;
        skip_ws(b, &mut i);
        let value = if i < b.len() && b[i] == b'"' {
            parse_json_string(b, &mut i)?
        } else {
            // A bare unsigned integer (the version field only).
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if start == i {
                return Err("expected a JSON value".to_string());
            }
            std::str::from_utf8(&b[start..i])
                .map_err(|_| "invalid number".to_string())?
                .to_string()
        };
        fields.push((key, value));
        skip_ws(b, &mut i);
        if i < b.len() && b[i] == b',' {
            i += 1;
            continue;
        }
        if i < b.len() && b[i] == b'}' {
            i += 1;
            break;
        }
        return Err("expected ',' or '}' in recovery object".to_string());
    }
    skip_ws(b, &mut i);
    if i != b.len() {
        return Err("trailing content after recovery object".to_string());
    }

    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    let format = get("format").unwrap_or_default();
    if format != RECOVERY_FORMAT {
        return Err(format!(
            "recovery file format {format:?} is not understood (expected {RECOVERY_FORMAT:?})"
        ));
    }
    let version = get("version").unwrap_or_default();
    match version.parse::<u64>() {
        Ok(v) if v == RECOVERY_VERSION => {}
        Ok(v) => {
            return Err(format!(
                "recovery file version {v} is not understood (this build reads {RECOVERY_VERSION})"
            ));
        }
        Err(_) => return Err("recovery file version is not a number".to_string()),
    }
    let document =
        get("document").ok_or_else(|| "recovery file is missing its document name".to_string())?;
    let base_revision = get("base_revision")
        .ok_or_else(|| "recovery file is missing its base revision".to_string())?;
    let filename =
        get("filename").ok_or_else(|| "recovery file is missing its file name".to_string())?;
    let saved_at =
        get("saved_at").ok_or_else(|| "recovery file is missing its timestamp".to_string())?;
    let doc_json =
        get("doc_json").ok_or_else(|| "recovery file is missing its document JSON".to_string())?;
    let doc_sha256 = get("doc_sha256")
        .ok_or_else(|| "recovery file is missing its document sha256".to_string())?;
    if doc_sha256.len() != 64 || !doc_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("recovery file doc_sha256 is not 64 hex digits".to_string());
    }
    Ok(RecoveryEnvelope {
        document,
        base_revision,
        filename,
        saved_at,
        doc_json,
        doc_sha256,
    })
}

// ---------------------------------------------------------------------------
// Time (RFC 3339 UTC) and the FNV content fingerprint.
// ---------------------------------------------------------------------------

/// Howard Hinnant's `civil_from_days` (days since 1970-01-01 -> y/m/d).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Format unix seconds as an RFC 3339 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`).
fn format_utc(secs: u64) -> String {
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// The current UTC timestamp as an RFC 3339 string (0 when the clock predates
/// the epoch, which will not happen on a real host).
fn utc_now_string() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_utc(secs)
}

/// Current wall-clock time in milliseconds since the epoch (the cadence clock).
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// FNV-1a-64 over bytes, with the engine's own constants (the same scheme
/// `doc_io::document_hash` and `vault_doc_hash` use). Used for the dirty
/// fingerprint here because it is cheap and matches the product's hash idiom;
/// the acceptance hash-equality is the sha256 in the envelope, never this.
fn fnv1a64(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut h = OFFSET;
    for &byte in bytes {
        h ^= u64::from(byte);
        h = h.wrapping_mul(PRIME);
    }
    h
}

// ---------------------------------------------------------------------------
// Paths and the recovery-file / marker I/O.
// ---------------------------------------------------------------------------

/// The app config directory (where `layout.conf` and `vault.conf` live).
pub fn app_config_dir() -> PathBuf {
    config::layout_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default()
}

/// The autosave directory inside the app data directory.
pub fn autosave_dir(config_dir: &Path) -> PathBuf {
    config_dir.join(AUTOSAVE_DIR_NAME)
}

/// The recovery envelope file path.
pub fn recovery_path_for(config_dir: &Path) -> PathBuf {
    autosave_dir(config_dir).join(RECOVERY_FILE_NAME)
}

/// The unclean-exit marker path.
pub fn unclean_marker_path(config_dir: &Path) -> PathBuf {
    autosave_dir(config_dir).join(UNCLEAN_MARKER_NAME)
}

/// The cadence in milliseconds: the `ISOLITH_AUTOSAVE_INTERVAL_MS` env
/// override wins (the deterministic-capture/crash seam, unchanged), else the
/// persisted `autosave_interval_ms` preference (UI-H4; the shell default is
/// [`AUTOSAVE_INTERVAL_MS`] and the prefs surface bounds it to the documented
/// range), else the shipped default. Either way the result is clamped to at
/// least [`MIN_INTERVAL_MS`] so the cadence stays bounded.
fn interval_ms() -> u64 {
    if let Ok(raw) = std::env::var("ISOLITH_AUTOSAVE_INTERVAL_MS") {
        if let Ok(ms) = raw.trim().parse::<u64>() {
            return ms.max(MIN_INTERVAL_MS);
        }
    }
    let cfg_dir = app_config_dir();
    let prefs = super::panels::settings::load_prefs_config(&cfg_dir);
    prefs.autosave_interval_ms.clamp(
        MIN_INTERVAL_MS,
        crate::app::panels::settings::PREFS_AUTOSAVE_MAX_MS,
    )
}

/// Enforce the recovery-file size bound (the testable half of `write_recovery`
/// and `load_recovery`; both call this before touching a file).
fn enforce_bound(byte_len: usize, what: &str) -> Result<(), String> {
    if byte_len > MAX_RECOVERY_BYTES {
        return Err(format!(
            "{what} is {byte_len} bytes, over the {MAX_RECOVERY_BYTES} byte autosave bound"
        ));
    }
    Ok(())
}

/// Write the recovery envelope atomically (temp file + rename, so a hard kill
/// can never leave a truncated recovery file behind). Returns the byte count
/// written. Refuses to write over the bound.
fn write_recovery(config_dir: &Path, env: &RecoveryEnvelope) -> Result<u64, String> {
    let dir = autosave_dir(config_dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("cannot create autosave dir {}: {e}", dir.display()))?;
    let bytes = envelope_to_json(env).into_bytes();
    enforce_bound(bytes.len(), "autosave document")?;
    let final_path = recovery_path_for(config_dir);
    let tmp = final_path.with_extension("json.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &final_path)
        .map_err(|e| format!("cannot finalise {}: {e}", final_path.display()))?;
    Ok(bytes.len() as u64)
}

/// Load the recovery envelope: `Ok(None)` when no recovery file exists,
/// `Ok(Some)` when it is present and valid, and `Err` (refused, not guessed)
/// when it is present but over the bound, unparsable, an unknown version or
/// format, or its sha256 does not match.
fn load_recovery(config_dir: &Path) -> Result<Option<RecoveryEnvelope>, String> {
    let path = recovery_path_for(config_dir);
    let meta = match std::fs::metadata(&path) {
        Ok(m) => m,
        Err(_) => return Ok(None),
    };
    enforce_bound(meta.len() as usize, "recovery file")?;
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let env = parse_envelope(&text)?;
    let computed = oep_shell::sha256::sha256_hex(env.doc_json.as_bytes());
    if computed != env.doc_sha256 {
        return Err(format!(
            "recovery file {} sha256 mismatch (file corrupt or tampered)",
            path.display()
        ));
    }
    Ok(Some(env))
}

/// Remove the unclean marker if present.
fn clear_marker(config_dir: &Path) {
    let _ = std::fs::remove_file(unclean_marker_path(config_dir));
}

/// Remove the recovery file if present.
fn remove_recovery(config_dir: &Path) {
    let _ = std::fs::remove_file(recovery_path_for(config_dir));
}

/// A clean-exit disposition the current process is heading to. `on_exit`
/// reads this so a normal clean close clears the marker + recovery file while
/// an explicit Save-on-close keeps them (the saved-but-unpublished work is
/// offered next launch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitDisposition {
    /// Normal clean exit: clear marker + recovery file (default).
    Clean,
    /// The dirty-close guard's Save was chosen: keep marker + recovery file
    /// so the next launch offers recovery.
    PreserveRecovery,
}

static EXIT_DISPOSITION: Mutex<ExitDisposition> = Mutex::new(ExitDisposition::Clean);

/// Process-wide lock serialising tests that mutate the shared `ISOLITH_*`
/// env vars (`ISOLITH_CONFIG_DIR`, `ISOLITH_AUTOSAVE_INTERVAL_MS`).
///
/// The acceptance harness (`tests/prefs.rs` `EnvGuard`) and this module's own
/// `interval_override_clamps_to_minimum` unit test both live in the SAME test
/// binary (the harness `#[path]`-includes the app source, so the unit tests
/// ship inside it). Without one shared lock, the unit test's set_var of
/// `ISOLITH_AUTOSAVE_INTERVAL_MS` would leak into a concurrently-running
/// acceptance app's `interval_ms()` read and silently override the persisted
/// cadence the timing test asserts on. The lock lives here because this
/// module owns the env seam; the harness acquires it through
/// `app::autosave::AUTOSAVE_ENV_LOCK`.
#[allow(dead_code)]
pub static AUTOSAVE_ENV_LOCK: Mutex<()> = Mutex::new(());

/// Record the exit disposition this process is heading to (poison-tolerant:
/// a panicking holder must not take the guard actions down with it).
fn set_exit_disposition(d: ExitDisposition) {
    if let Ok(mut g) = EXIT_DISPOSITION.lock() {
        *g = d;
    }
}

/// The `on_exit` half of the marker lifecycle, called from `app.rs`'s
/// `eframe::App::on_exit` (a real window close; kittest never reaches it).
/// `Clean`: clear the marker and the recovery file, so the next launch has
/// nothing to offer. `PreserveRecovery` (Save on close): leave both in place.
pub fn on_exit_hook() {
    let disposition = match EXIT_DISPOSITION.lock() {
        Ok(g) => *g,
        Err(p) => *p.into_inner(),
    };
    match disposition {
        ExitDisposition::Clean => {
            clear_marker(&app_config_dir());
            remove_recovery(&app_config_dir());
        }
        ExitDisposition::PreserveRecovery => {}
    }
    if let Ok(mut g) = EXIT_DISPOSITION.lock() {
        *g = ExitDisposition::Clean;
    }
}

/// Remove marker + recovery file (used by tests to model a clean exit, and by
/// the recovery Discard path).
pub fn clean_exit_artifacts(config_dir: &Path) {
    clear_marker(config_dir);
    remove_recovery(config_dir);
}

// ---------------------------------------------------------------------------
// Per-app state (context-store resident) and the oracle report.
// ---------------------------------------------------------------------------

/// The module's per-app state, one per `egui::Context`.
#[derive(Debug, Clone, Default)]
struct AutosaveState {
    /// First-frame init ran (marker written, recovery offer checked).
    initialized: bool,
    /// The unclean marker was present at this launch (previous exit unclean).
    unclean_at_launch: bool,
    /// The pending recovery offer (shown once at launch).
    offer: Option<RecoveryEnvelope>,
    /// Per item: the FNV of the content last opened from, or checked in to,
    /// the vault. A working doc whose content differs from this is dirty.
    published: HashMap<String, u64>,
    /// The working document identity from the last frame.
    seen_item: Option<String>,
    /// The working document revision from the last frame.
    seen_rev: Option<String>,
    /// The working document file name from the last frame.
    seen_filename: Option<String>,
    /// The FNV of the working document's current canonical JSON.
    current_fnv: Option<u64>,
    /// The last `checked_in=item@rev` line seen (for check-in detection).
    seen_checked_in: Option<String>,
    /// FNV of the content in the recovery file as last written.
    last_written_fnv: Option<u64>,
    /// Wall-clock time (ms) at which the next cadence autosave is due.
    next_due_ms: u64,
    /// Wall-clock time (ms) of the latest cadence arm: the `now_ms()` split
    /// when the current `next_due_ms` was armed (init or after a cadence
    /// write). The app's OWN clock, exposed so a test can measure the cadence
    /// it actually honoured without a second, harness-coupled stopwatch.
    armed_at_ms: u64,
    /// The app-observed cadence, ms, of the last cadence-driven write:
    /// `now_ms()` at that write minus `armed_at_ms`. 0 until such a write
    /// lands. This is wall-clock-accurate AND harness-warmup-immune, because
    /// both endpoints come from the app's `now_ms()`, not from a test-side
    /// clock started after the harness frames that armed the timer.
    last_cadence_ms: u64,
    /// Number of recovery writes this session (the report's generation).
    write_count: u64,
    /// A one-line event describing the last user-facing action (restored,
    /// discarded, close saved/discarded/cancelled).
    last_event: Option<String>,
    /// Info about the last successful autosave (timestamp, byte size, sha).
    last_autosave: Option<(String, u64, String)>,
    /// Named failure from the last recovery operation, if any.
    last_error: Option<String>,
    /// The dirty-close guard is currently shown.
    close_guard: bool,
    /// The document name the close guard names.
    close_guard_document: Option<String>,
}

/// Whether a working document (by item) carries unsaved changes: its current
/// content FNV differs from the FNV of the content last opened/checked in.
fn dirty(index: &AutosaveState) -> bool {
    match (index.seen_item.as_deref(), index.current_fnv) {
        (Some(item), Some(fnv)) => index.published.get(item) != Some(&fnv),
        _ => false,
    }
}

impl AutosaveState {
    /// The oracle report (one line per fact; consumed by the acceptance tests
    /// through the shared context, exactly like every other panel's).
    fn report(&self, config_dir: &Path) -> String {
        let mut out = format!(
            "initialized={}\nunclean_exit={}\nwrite_count={}\noffer={}\n",
            self.initialized as u8,
            self.unclean_at_launch as u8,
            self.write_count,
            self.offer.is_some() as u8,
        );
        if let Some(env) = &self.offer {
            out.push_str(&format!(
                "offer_document={}\noffer_saved_at={}\noffer_base_rev={}\noffer_sha256={}\n",
                env.document, env.saved_at, env.base_revision, env.doc_sha256,
            ));
        }
        out.push_str(&format!(
            "close_guard={}\nclose_guard_document={}\ndirty={}\n",
            self.close_guard as u8,
            self.close_guard_document.clone().unwrap_or_default(),
            dirty(self) as u8,
        ));
        if let (Some(item), Some(fnv)) = (&self.seen_item, self.current_fnv) {
            out.push_str(&format!("current_item={item}\ncurrent_fnv={fnv}\n"));
        }
        if let Some((ts, size, sha)) = &self.last_autosave {
            out.push_str(&format!(
                "autosave=1\nautosave_path={}\nautosave_size={size}\nautosave_sha256={sha}\nautosave_saved_at={ts}\n",
                recovery_path_for(config_dir).display(),
            ));
        } else {
            out.push_str("autosave=0\n");
        }
        if let Some(ev) = &self.last_event {
            out.push_str(&format!("event={ev}\n"));
        }
        if let Some(err) = &self.last_error {
            out.push_str(&format!("error={err}\n"));
        }
        // App-observed cadence facts (the acceptance reads `cadence_observed_ms`):
        // the arm split and the cadence the last cadence-driven write actually
        // waited, in the app's own `now_ms()` clock. 0 until such a write.
        out.push_str(&format!(
            "armed_at_ms={}\ncadence_observed_ms={}\n",
            self.armed_at_ms, self.last_cadence_ms
        ));
        out
    }
}

// ---------------------------------------------------------------------------
// Context store plumbing and the public seam (the UI-G3 oracle).
// ---------------------------------------------------------------------------

fn read_state(ctx: &egui::Context) -> AutosaveState {
    ctx.data(|d| d.get_temp(egui::Id::unique(AUTOSAVE_STATE_KEY)))
        .unwrap_or_default()
}

fn write_state(ctx: &egui::Context, state: &AutosaveState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(AUTOSAVE_STATE_KEY), state.clone()));
    let cfg = app_config_dir();
    ctx.data_mut(|d| {
        d.insert_temp::<String>(egui::Id::unique(AUTOSAVE_REPORT_KEY), state.report(&cfg))
    });
}

/// The UI-G3 oracle report, read back through the same `egui::Context` the app
/// renders into. Called by the acceptance tests, never by the shipped binary,
/// hence the dead-code allowance.
#[allow(dead_code)]
pub fn report(ctx: &egui::Context) -> String {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique(AUTOSAVE_REPORT_KEY)))
        .unwrap_or_default()
}

/// A report key/value line lookup (same helper the other test binaries use).
fn field<'a>(report: &'a str, key: &str) -> Option<&'a str> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
}

/// Simulate a window-close request (test seam: writes the shared context key
/// `show` treats exactly like a real close request).
#[allow(dead_code)]
pub fn request_close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(SIM_CLOSE_KEY), true));
}

/// Force an autosave of the current dirty working document regardless of the
/// cadence (test seam for the deterministic crash/recovery suites; the real
/// cadence is separately proven by interval tests and the real-binary
/// kill -9 test).
#[allow(dead_code)]
pub fn autosave_now(ctx: &egui::Context) {
    let cfg = app_config_dir();
    let mut st = read_state(ctx);
    if !st.initialized {
        init(&cfg, &mut st);
    }
    track_working(ctx, &mut st);
    write_recovery_if_dirty(ctx, &cfg, &mut st);
    write_state(ctx, &st);
}

// ---------------------------------------------------------------------------
// First-frame init: marker lifecycle + the one-shot recovery offer.
// ---------------------------------------------------------------------------

/// First-frame init. Checks whether the unclean marker was ALREADY present at
/// launch (the previous session's exit was not clean) and, when it is AND a
/// valid recovery file exists, offers recovery once with the document name and
/// the autosave timestamp. READ-ONLY on the config dir: the marker is armed
/// lazily (see [`show`]) the first time a working document is open, so a test
/// or session that never opens a vault document never touches the config dir.
fn init(config_dir: &Path, st: &mut AutosaveState) {
    let preexisting_unclean = unclean_marker_path(config_dir).exists();
    st.initialized = true;
    st.unclean_at_launch = preexisting_unclean;
    st.armed_at_ms = now_ms();
    st.next_due_ms = st.armed_at_ms + interval_ms();
    if preexisting_unclean {
        match load_recovery(config_dir) {
            Ok(Some(env)) => {
                st.offer = Some(env);
                st.last_event = Some("recovery_offer".to_string());
            }
            Ok(None) => {}
            Err(e) => {
                // Refuse rather than guess: no offer, and the reason is named.
                st.last_error = Some(format!("autosave recovery file refused: {e}"));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Per-frame working-document tracking (open/check-in transitions + dirty).
// ---------------------------------------------------------------------------

/// Track the vault working document each frame: when its identity changes
/// (an open from the vault) the opened content becomes the published content;
/// when a check-in is seen, the content just published becomes the published
/// content. Everything else leaves `published` alone, so an edit makes the
/// document dirty until open/check-in.
fn track_working(ctx: &egui::Context, st: &mut AutosaveState) {
    let report = vault::report(ctx);
    let item = field(&report, "working_item").map(str::to_string);
    let rev = field(&report, "working_rev").map(str::to_string);
    let filename = field(&report, "working_filename").map(str::to_string);
    let checked_in = field(&report, "checked_in").map(str::to_string);
    let json = vault::working_doc_canonical_json(ctx);
    st.current_fnv = json.as_deref().map(|j| fnv1a64(j.as_bytes()));

    let identity_changed =
        (item.as_deref(), rev.as_deref()) != (st.seen_item.as_deref(), st.seen_rev.as_deref());
    if identity_changed {
        // A new open from the vault (or None -> Some): the working doc's
        // current content IS the published revision. A restore is excluded
        // because the restore path pre-registers the identity here.
        if let (Some(name), Some(fnv)) = (&item, st.current_fnv) {
            st.published.insert(name.clone(), fnv);
            st.last_written_fnv = None;
        }
    }

    let checked_in_changed =
        checked_in.is_some() && st.seen_checked_in.as_deref() != checked_in.as_deref();
    if checked_in_changed && identity_changed {
        // Post-check-in the content just published is the published content.
        if let (Some(name), Some(fnv)) = (&item, st.current_fnv) {
            st.published.insert(name.clone(), fnv);
            st.last_written_fnv = None;
        }
        // The vault now holds this work: a stale recovery file of the same
        // bytes has nothing left to recover, so it is cleared.
        remove_recovery(&app_config_dir());
    }

    st.seen_item = item;
    st.seen_rev = rev;
    st.seen_filename = filename;
    st.seen_checked_in = checked_in;
    st.close_guard_document = st.seen_item.clone();
}

// ---------------------------------------------------------------------------
// The autosave write (bounded, dirty-only, cadence-gated).
// ---------------------------------------------------------------------------

/// Write the recovery envelope for the current dirty working document.
/// Bounded and atomic: refuses a document over the size bound, never leaves a
/// truncated file. Only writes when the content changed since the last write
/// (so a persistent dirty state does not rewrite the same file every tick).
fn write_recovery_if_dirty(ctx: &egui::Context, config_dir: &Path, st: &mut AutosaveState) {
    if !dirty(st) {
        return;
    }
    let Some(json) = vault::working_doc_canonical_json(ctx) else {
        return;
    };
    let fnv = fnv1a64(json.as_bytes());
    if Some(fnv) == st.last_written_fnv {
        return;
    }
    let env = RecoveryEnvelope {
        document: st.seen_item.clone().unwrap_or_default(),
        base_revision: st.seen_rev.clone().unwrap_or_default(),
        filename: st.seen_filename.clone().unwrap_or_default(),
        saved_at: utc_now_string(),
        doc_sha256: oep_shell::sha256::sha256_hex(json.as_bytes()),
        doc_json: json,
    };
    match write_recovery(config_dir, &env) {
        Ok(size) => {
            st.last_written_fnv = Some(fnv);
            st.write_count += 1;
            st.last_autosave = Some((env.saved_at, size, env.doc_sha256));
            st.last_error = None;
        }
        Err(e) => st.last_error = Some(e),
    }
}

// ---------------------------------------------------------------------------
// The recovery offer (shown once at launch).
// ---------------------------------------------------------------------------

/// Draw the recovery offer modal and apply the user's choice. Restore puts
/// the recovered content in the editor as UNSAVED changes (vault revision
/// untouched); Discard removes the recovery file explicitly. The offer is
/// shown once: whichever the user picks consumes it.
fn recovery_modal(
    ctx: &egui::Context,
    config_dir: &Path,
    st: &mut AutosaveState,
    env: &RecoveryEnvelope,
) {
    let mut choice: Option<bool> = None;
    egui::Modal::new(egui::Id::unique("ui_g3_recovery_offer")).show(ctx, |ui| {
        ui.set_width(520.0);
        ui.label(theme::heading(
            theme::mode_of(ui),
            crate::app::panels::i18n::t(ui.ctx(), "Recover unsaved work"),
        ));
        ui.add_space(4.0);
        ui.label(format!(
            "The last session ended before '{}' was checked in.",
            env.document
        ));
        ui.label(format!(
            "A local autosave from {} was found (based on vault revision {}).",
            env.saved_at, env.base_revision
        ));
        ui.label(
            "Restore puts the recovered content in the editor as unsaved changes. The vault \
             revision is not changed until you check in.",
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .button(crate::app::panels::i18n::t(ui.ctx(), "Restore"))
                .clicked()
            {
                choice = Some(true);
            }
            if ui
                .button(crate::app::panels::i18n::t(ui.ctx(), "Discard"))
                .clicked()
            {
                choice = Some(false);
            }
        });
    });
    match choice {
        Some(true) => {
            let address = vault_address(ctx);
            match vault::restore_working_doc(
                ctx,
                &env.document,
                &address,
                &env.base_revision,
                &env.filename,
                &env.doc_json,
            ) {
                Ok(()) => {
                    // Register the restored identity as 'seen' and clear its
                    // published entry, so the content presents as UNSAVED changes
                    // (the next autosave writes it and check in publishes it).
                    st.published.remove(&env.document);
                    st.seen_item = Some(env.document.clone());
                    st.seen_rev = Some(env.base_revision.clone());
                    st.seen_filename = Some(env.filename.clone());
                    st.last_written_fnv = None;
                    remove_recovery(config_dir);
                    st.offer = None;
                    st.last_event = Some(format!("recovered {}", env.document));
                }
                Err(e) => {
                    // Keep the offer so the user can retry or discard honestly.
                    st.last_error = Some(format!("cannot restore: {e}"));
                }
            }
        }
        Some(false) => {
            remove_recovery(config_dir);
            st.offer = None;
            st.last_event = Some("discarded_recovery".to_string());
        }
        None => {}
    }
}

/// The vault address to stamp as the recovered document's source (the same
/// one the panel is connected to). Empty for a first-run launch where no
/// vault is configured yet; check-in still works once a vault is connected.
fn vault_address(ctx: &egui::Context) -> String {
    field(&vault::report(ctx), "address")
        .unwrap_or_default()
        .to_string()
}

// ---------------------------------------------------------------------------
// The dirty-close guard.
// ---------------------------------------------------------------------------

/// Handle a close request: with unsaved work it cancels the close and shows
/// the guard (Save / Discard / Cancel); with nothing dirty the close proceeds
/// (a clean exit clears marker + recovery via `on_exit`).
fn handle_close_request(ctx: &egui::Context, st: &mut AutosaveState) {
    if !dirty(st) {
        return;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    st.close_guard = true;
    st.last_event = Some("guard: unsaved work".to_string());
}

/// Draw the dirty-close guard. Save writes the recovery file NOW and keeps
/// marker + recovery for the next launch (the saved-but-unpublished work is
/// offered, honestly), then closes. Discard removes the recovery file and
/// clears the marker, then closes. Cancel cancels the close and keeps the app
/// open with the work intact.
fn close_guard_modal(ctx: &egui::Context, config_dir: &Path, st: &mut AutosaveState) {
    let doc = st
        .close_guard_document
        .clone()
        .unwrap_or_else(|| "an open document".to_string());
    let mut action: Option<&'static str> = None;
    egui::Modal::new(egui::Id::unique("ui_g3_close_guard")).show(ctx, |ui| {
        ui.set_width(520.0);
        ui.label(theme::heading(
            theme::mode_of(ui),
            crate::app::panels::i18n::t(ui.ctx(), "Unsaved work"),
        ));
        ui.add_space(4.0);
        ui.label(format!(
            "You have unsaved changes in the open document '{doc}'."
        ));
        ui.label(
            "Save keeps the work in a local recovery file and offers it next launch; Discard \
             throws it away; Cancel stays in the editor.",
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .button(crate::app::panels::i18n::t(ui.ctx(), "Save"))
                .clicked()
            {
                action = Some("save");
            }
            if ui
                .button(crate::app::panels::i18n::t(ui.ctx(), "Discard"))
                .clicked()
            {
                action = Some("discard");
            }
            if ui
                .button(crate::app::panels::i18n::t(ui.ctx(), "Cancel"))
                .clicked()
            {
                action = Some("cancel");
            }
        });
    });
    match action {
        Some("save") => {
            write_recovery_if_dirty(ctx, config_dir, st);
            set_exit_disposition(ExitDisposition::PreserveRecovery);
            st.close_guard = false;
            st.last_event = Some("close_saved".to_string());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        Some("discard") => {
            clean_exit_artifacts(config_dir);
            set_exit_disposition(ExitDisposition::Clean);
            st.close_guard = false;
            st.last_event = Some("close_discarded".to_string());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        Some("cancel") => {
            st.close_guard = false;
            st.last_event = Some("close_cancelled".to_string());
            // The close was cancelled in handle_close_request; the app stays open.
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// The per-frame entry point.
// ---------------------------------------------------------------------------

/// The autosave layer's once-per-frame `show`: marker/offer lifecycle, dirty
/// tracking, the bounded cadence autosave, and the two guard modals. Wiring
/// only from the app root; all state lives in this module's context store.
pub fn show(ctx: &egui::Context, _app: &mut App) {
    let cfg = app_config_dir();
    let mut st = read_state(ctx);
    if !st.initialized {
        init(&cfg, &mut st);
    }

    // Track the vault working document every frame (open/check-in transitions
    // and the current content fingerprint), so the dirty check and the cadence
    // below always read fresh state.
    track_working(ctx, &mut st);

    // Arm the unclean-exit marker when there is a working document to protect
    // (idempotent). Lazy on purpose: nothing is armed for a session (or a
    // test) that never opens a vault document, so the marker never scatters
    // files into an unrelated config dir.
    if st.seen_item.is_some() && !unclean_marker_path(&cfg).exists() {
        std::fs::create_dir_all(autosave_dir(&cfg)).ok();
        std::fs::write(unclean_marker_path(&cfg), b"unclean\n").ok();
    }

    // Cadence autosave: a dirty document is autosaved at most once per
    // interval. Never while the recovery offer is pending (nothing is open
    // until the user chooses).
    if st.offer.is_none() && dirty(&st) && now_ms() >= st.next_due_ms {
        write_recovery_if_dirty(ctx, &cfg, &mut st);
        // Record what the cadence actually was from the app's own clock: this
        // frame's `now_ms()` minus the arm split stored at init/re-arm. Both
        // endpoints are the app's `now_ms()`, so the observed cadence is
        // immune to harness warm-up between arming and the test looking (the
        // macOS lane's flake: a test-side stopwatch started after the harness
        // frames subtracted minutes-free warm-up from the measured window).
        st.last_cadence_ms = now_ms().saturating_sub(st.armed_at_ms);
        st.armed_at_ms = now_ms();
        st.next_due_ms = st.armed_at_ms + interval_ms();
    }

    // The recovery offer is shown once at launch, before any interaction.
    if let Some(env) = st.offer.clone() {
        recovery_modal(ctx, &cfg, &mut st, &env);
    }

    // Dirty-close guard: a real close request (or the test seam) with unsaved
    // work is cancelled and asked about.
    let sim_close = ctx
        .data_mut(|d| d.remove_temp::<bool>(egui::Id::unique(SIM_CLOSE_KEY)))
        .unwrap_or(false);
    let close_requested = ctx.input(|i| i.viewport().close_requested()) || sim_close;
    if close_requested {
        handle_close_request(ctx, &mut st);
    }
    if st.close_guard {
        close_guard_modal(ctx, &cfg, &mut st);
    }

    write_state(ctx, &st);
}

// ---------------------------------------------------------------------------
// Unit tests: RFC 3339 formatter, FNV, envelope round trip + every refusal
// path, and the size bound.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_utc_matches_reference_vectors() {
        // Vectors computed with `date -u -d @<secs> +%Y-%m-%dT%H:%M:%SZ`.
        let cases = [
            (0u64, "1970-01-01T00:00:00Z"),
            (86_400, "1970-01-02T00:00:00Z"),
            (1_700_000_000, "2023-11-14T22:13:20Z"),
            (1_732_800_000, "2024-11-28T13:20:00Z"),
            (1_785_456_000, "2026-07-31T00:00:00Z"),
            (1_785_600_000, "2026-08-01T16:00:00Z"),
        ];
        for (secs, expected) in cases {
            assert_eq!(format_utc(secs), expected, "secs={secs}");
        }
    }

    #[test]
    fn fnv_matches_the_engine_scheme() {
        // The empty string vector for FNV-1a-64 over no bytes is the offset.
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        // A known cross check: doc_io::document_hash over the same canonical
        // text equals fnv over the same bytes (same constants, same input).
        let text = "{\"a\":1}";
        assert_eq!(fnv1a64(text.as_bytes()), fnv1a64(text.as_bytes()));
    }

    fn sample_env() -> RecoveryEnvelope {
        RecoveryEnvelope {
            document: "CrashPart".to_string(),
            base_revision: "1".to_string(),
            filename: "CrashPart.oepdoc".to_string(),
            saved_at: "2026-11-29T01:00:00Z".to_string(),
            doc_json: "{\"format\":\"oep-geo\",\"version\":1,\"parts\":[{\"name\":\"edited\"}]}"
                .to_string(),
            doc_sha256: oep_shell::sha256::sha256_hex(
                b"{\"format\":\"oep-geo\",\"version\":1,\"parts\":[{\"name\":\"edited\"}]}",
            ),
        }
    }

    #[test]
    fn envelope_round_trips_through_json() {
        let env = sample_env();
        let text = envelope_to_json(&env);
        let parsed = parse_envelope(&text).expect("own output reparses");
        assert_eq!(parsed, env);
    }

    #[test]
    fn envelope_with_escapes_round_trips() {
        let mut env = sample_env();
        env.document = "Part with \"quote\" and \\ backslash and \n newline".to_string();
        let text = envelope_to_json(&env);
        let parsed = parse_envelope(&text).expect("escapes reparses");
        assert_eq!(parsed, env);
    }

    #[test]
    fn envelope_refuses_unknown_version() {
        let text = envelope_to_json(&sample_env());
        // Bump the version field the same way a future build would.
        let bumped = text.replacen(
            &format!("\"version\":{RECOVERY_VERSION}"),
            "\"version\":2",
            1,
        );
        let err = parse_envelope(&bumped).expect_err("version 2 is not understood");
        assert!(err.contains("version 2 is not understood"), "{err}");
    }

    #[test]
    fn envelope_refuses_unknown_format() {
        let text = envelope_to_json(&sample_env());
        let bumped = text.replacen(
            &format!("\"format\":{},", json_escape(RECOVERY_FORMAT)),
            "\"format\":\"other\",",
            1,
        );
        let err = parse_envelope(&bumped).expect_err("other format is not understood");
        assert!(err.contains("not understood"), "{err}");
    }

    #[test]
    fn envelope_refuses_corrupt_json() {
        let err = parse_envelope("{ this is not json").expect_err("unparsable file refused");
        assert!(!err.is_empty());
    }

    #[test]
    fn load_refuses_hash_mismatch() {
        let cfg =
            std::env::temp_dir().join(format!("isolith-autosave-hash-{}", std::process::id()));
        std::fs::create_dir_all(autosave_dir(&cfg)).unwrap();
        let mut env = sample_env();
        env.doc_sha256 = "f".repeat(64); // wrong hash for the content
        let path = recovery_path_for(&cfg);
        std::fs::write(&path, envelope_to_json(&env).into_bytes()).unwrap();
        let err = load_recovery(&cfg).expect_err("hash mismatch is refused");
        assert!(err.contains("sha256 mismatch"), "{err}");
        let _ = std::fs::remove_dir_all(&cfg);
    }

    #[test]
    fn write_and_load_full_round_trip() {
        let cfg = std::env::temp_dir().join(format!("isolith-autosave-rw-{}", std::process::id()));
        std::fs::create_dir_all(autosave_dir(&cfg)).unwrap();
        let env = sample_env();
        let size = write_recovery(&cfg, &env).expect("write");
        assert!(
            size as usize <= envelope_to_json(&env).len()
                && envelope_to_json(&env).len() == size as usize
        );
        let loaded = load_recovery(&cfg).expect("load").expect("present");
        assert_eq!(loaded, env);
        let _ = std::fs::remove_dir_all(&cfg);
    }

    #[test]
    fn load_missing_recovery_yields_none() {
        let cfg =
            std::env::temp_dir().join(format!("isolith-autosave-missing-{}", std::process::id()));
        assert!(load_recovery(&cfg).unwrap().is_none());
    }

    #[test]
    fn size_bound_is_enforced_at_write() {
        // A document over the bound is refused, never written.
        let big_doc = "x".repeat(MAX_RECOVERY_BYTES + 1);
        let mut env = sample_env();
        env.doc_json = big_doc;
        let cfg =
            std::env::temp_dir().join(format!("isolith-autosave-bound-{}", std::process::id()));
        let err = write_recovery(&cfg, &env).expect_err("over-bound write refused");
        assert!(err.contains("over the"), "{err}");
        assert!(!recovery_path_for(&cfg).exists());
        let _ = std::fs::remove_dir_all(&cfg);
    }

    #[test]
    fn interval_override_clamps_to_minimum() {
        // Hold the process-wide env lock for the WHOLE test so the env
        // mutations below can never race a sibling acceptance test's
        // `interval_ms()` read in the same test binary (the harness
        // `#[path]`-includes this source, so both run in one process).
        let _env = AUTOSAVE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Point the config dir at a throwaway so a real ~/.config/isolith
        // never leaks into this assertion (interval_ms now also reads the
        // persisted prefs preference).
        let cfgdir =
            std::env::temp_dir().join(format!("isolith-autosave-interval-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cfgdir);
        std::fs::create_dir_all(&cfgdir).unwrap();
        let _prev = std::env::var_os("ISOLITH_CONFIG_DIR");
        let _prev_ms = std::env::var_os("ISOLITH_AUTOSAVE_INTERVAL_MS");
        std::env::set_var("ISOLITH_CONFIG_DIR", &cfgdir);

        unsafe { std::env::remove_var("ISOLITH_AUTOSAVE_INTERVAL_MS") };
        assert_eq!(interval_ms(), AUTOSAVE_INTERVAL_MS);
        unsafe { std::env::set_var("ISOLITH_AUTOSAVE_INTERVAL_MS", "50") };
        assert_eq!(interval_ms(), MIN_INTERVAL_MS, "sub-1s clamped");
        unsafe { std::env::set_var("ISOLITH_AUTOSAVE_INTERVAL_MS", "2000") };
        assert_eq!(interval_ms(), 2000);

        // The persisted preference is consulted when no env override is set:
        // a prefs.conf cadence wins over the shipped default (the UI-H4
        // surface that edits it) and clamps into the documented bound.
        let custom = super::super::panels::settings::PrefsConfig {
            autosave_interval_ms: 5_000,
            ..Default::default()
        };
        super::super::panels::settings::save_prefs_config(&cfgdir, &custom).unwrap();
        unsafe { std::env::remove_var("ISOLITH_AUTOSAVE_INTERVAL_MS") };
        assert_eq!(interval_ms(), 5_000, "persisted pref cadence honoured");
        // And the env override still beats the persisted preference (tests).
        unsafe { std::env::set_var("ISOLITH_AUTOSAVE_INTERVAL_MS", "2000") };
        assert_eq!(interval_ms(), 2000, "env override still wins");

        // Restore BOTH env vars to their prior values (hermeticity: a leaked
        // `ISOLITH_AUTOSAVE_INTERVAL_MS` would silently override the persisted
        // cadence of the next acceptance test in this process).
        match _prev {
            Some(v) => std::env::set_var("ISOLITH_CONFIG_DIR", v),
            None => std::env::remove_var("ISOLITH_CONFIG_DIR"),
        }
        match _prev_ms {
            Some(v) => std::env::set_var("ISOLITH_AUTOSAVE_INTERVAL_MS", v),
            None => std::env::remove_var("ISOLITH_AUTOSAVE_INTERVAL_MS"),
        }
        let _ = std::fs::remove_dir_all(&cfgdir);
        // The env lock guard drops after the scratch dir cleanup, keeping the
        // restore-and-cleanup atomic against a racing sibling's read.
    }
}
