//! UI-G2 UI-HISTORY-PANEL: revision history and restore.
//!
//! A history panel beside the vault panel, over the SAME connection, the SAME
//! adapter, and the SAME vault UI-G1 established. The card's rules:
//!
//! - Revisions are listed with revision number, timestamp, author or session,
//!   byte size and content digest, for the open or selected vault item.
//! - Any revision can be opened READ-ONLY to inspect it (a preview that NEVER
//!   marks the document dirty: it fetches the revision's bytes through the
//!   adapter and reports size + digest + a format note; it never touches the
//!   working document or `doc_io`).
//! - Restore NEVER rewrites history: it publishes the restored bytes as a NEW
//!   revision on top through `save_revisions_to_pdm`. The confirmation says
//!   exactly that before it happens, and the post-restore line names the new
//!   revision number after it succeeds.
//! - When the item is locked by someone else, restore is refused with the
//!   holder named (the same acquire -> 409 -> holder path the vault panel's
//!   check-in uses).
//! - When the vault is unreachable, the history view shows the CACHED metadata
//!   state honestly (stale, with the timestamp of the last successful fetch)
//!   and refuses restore rather than pretending. The cache is the last
//!   successful `revisions()` result kept in panel state, metadata only; the
//!   card mandates it for the honest stale view, and it is never a second
//!   store or an out-of-band revision cache (preview and restore always fetch
//!   live bytes through the adapter).
//!
//! COMPOSITION MODEL: identical to the vault panel and every other panel in
//! the shell. All per-app state lives in the egui context data store under
//! [`HISTORY_STATE_KEY`] (Clone, isolated per context, so the acceptance
//! tests read the report oracle like every other card's). The oracle is a
//! plain `String` under [`HISTORY_REPORT_KEY`]. Every vault-facing action is a
//! pure-ish `fn <verb> _on(state, ..) -> HistoryState` that mutates a
//! caller-owned copy, and the panel's frame collects button clicks and folds
//! them into its own copy through [`compose`].
//!
//! CROSS-PANEL CONNECTION: history.rs reads the vault panel's OWN report
//! oracle (`vault::report`) every frame to learn the vault address, the
//! connected state, the holder identity, the item list and the per-item lock
//! labels - the SAME connection UI-G1 owns, never a second service, never a
//! second store. It builds a fresh `PdmAdapter`/`PdmClient` against that
//! address per action exactly like the vault panel does. This file's only
//! contact with vault.rs is calling its public report (a registered call,
//! allowed by the owned-files rule); vault.rs is not edited.

use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;

use crate::app::App;
use crate::theme;

use oep_pdm::adapter::PdmAdapter;
use oep_pdm::api::{LockAcquireRequest, LockReleaseRequest};
use oep_pdm::client::PdmClient;

use super::vault;

/// Context-data key under which this panel's `HistoryState` lives.
pub const HISTORY_STATE_KEY: &str = "ui_g2_history_state";
/// Context-data key under which this panel writes its plain `String` report
/// (the UI-G2 oracle; read back through the same context like the others).
pub const HISTORY_REPORT_KEY: &str = "ui_g2_history_report";
/// Stable id of the item-selector chips row (so tests can find it by role).
pub const ITEM_CHIP_ROW_ID: &str = "ui_g2_history_items";
/// Stable id of the revision selection list (so tests can target a row).
pub const REV_LIST_ID: &str = "ui_g2_history_revs";
/// Fixed width (points) of the history overlay.
pub const HISTORY_WIDTH: f32 = 300.0;
/// Max height (points) of the revision scroll area.
const REVS_HEIGHT: f32 = 300.0;

/// One revision row (metadata only - the honest cached state on a stale view).
#[derive(Debug, Clone, PartialEq, Eq)]
struct RevRow {
    /// Server-assigned revision number (string).
    number: String,
    /// RFC 3339 creation timestamp.
    created_at: String,
    /// Acting principal that created the revision.
    created_by: String,
    /// Decoded file size in bytes.
    size: u64,
    /// Content address (sha-256 hex) of the stored bytes.
    digest: String,
    /// Lifecycle state.
    state: String,
}

/// A read-only preview of one revision (bytes fetched live through the
/// adapter; never applied to the working document, never marked dirty).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Preview {
    /// Revision number previewed.
    rev: String,
    /// Bytes fetched.
    size: u64,
    /// Content digest of the fetched bytes.
    digest: String,
    /// Format note (`oepdoc` part summary, or the raw format tag).
    note: String,
}

/// The panel's per-app state (context-data resident).
#[derive(Debug, Clone, Default)]
struct HistoryState {
    /// The history overlay is open.
    open: bool,
    /// First-frame sync ran.
    initialized: bool,
    /// The item whose revisions this panel shows.
    item: String,
    /// Client identity (mirrored from the vault report for lock verbs).
    holder: String,
    /// Resolved service address (mirrored from the vault report).
    address: String,
    /// Whether the last health probe / verb reached the service.
    connected: bool,
    /// Whether the last revisions() fetch failed (vault unreachable). When
    /// true the `revisions` list below is the CACHED metadata and restore is
    /// refused.
    stale: bool,
    /// RFC 3339 timestamp of the last successful revisions() fetch.
    last_fetch: Option<String>,
    /// Item catalogue at last sync: (name, lock label) per item. Lock label is
    /// what the vault report publishes (`you` / `held-by-<h>` / `free`).
    items: Vec<(String, String)>,
    /// Cached revision metadata (newest first; the last successful fetch).
    revisions: Vec<RevRow>,
    /// Selected revision number (highlighted row).
    selected: Option<String>,
    /// Read-only preview of a revision, if any.
    preview: Option<Preview>,
    /// The restore confirmation dialog is open.
    confirm_open: bool,
    /// Last successful restore record: (item, source_rev, new_rev).
    restored: Option<(String, String, String)>,
    /// Last failure / refusal message.
    error: Option<String>,
    /// First-frame work-item default already applied.
    defaulted_item: bool,
    /// The panel auto-refreshed on first open (so the listing appears without
    /// a manual Refresh, without re-fetching every frame).
    auto_loaded: bool,
}

impl HistoryState {
    /// Is `name` in the known item list?
    fn has_item(&self, name: &str) -> bool {
        self.items.iter().any(|(n, _)| n == name)
    }

    /// The lock label for an item (`you`/`held-by-x`/`free`/`unknown`).
    fn item_lock(&self, name: &str) -> String {
        self.items
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| "unknown".to_string())
    }

    /// The cached metadata line when the vault is unreachable.
    fn stale_line(&self) -> String {
        let ts = self
            .last_fetch
            .clone()
            .unwrap_or_else(|| "never".to_string());
        format!("history is stale: last successful fetch {ts}; vault unreachable")
    }

    /// One compact, machine-readable report line every frame (this card's
    /// oracle; consumed by the acceptance tests).
    fn report(&self) -> String {
        let mut out = format!(
            "panel_open={}\nitem={}\nconnected={}\nstale={}\nlast_fetch={}\nrevisions={}\n\
             selected={}\n",
            self.open,
            self.item,
            self.connected,
            self.stale,
            self.last_fetch.clone().unwrap_or_else(|| "-".to_string()),
            self.revisions.len(),
            self.selected.clone().unwrap_or_else(|| "-".to_string()),
        );
        for (name, lock) in &self.items {
            out.push_str(&format!("item={name};lock={lock}\n"));
        }
        for r in &self.revisions {
            out.push_str(&format!(
                "rev={};at={};by={};size={};sha256={};state={}\n",
                r.number, r.created_at, r.created_by, r.size, r.digest, r.state
            ));
        }
        if let Some(p) = &self.preview {
            out.push_str(&format!(
                "preview_rev={}\npreview_size={}\npreview_sha256={}\npreview_note={}\n",
                p.rev, p.size, p.digest, p.note
            ));
        }
        if self.confirm_open {
            out.push_str("restore_confirm=1\n");
            if let Some(sel) = &self.selected {
                out.push_str(&format!("restore_source={sel}\n"));
            }
        }
        if let Some((item, src, new)) = &self.restored {
            out.push_str(&format!("restored={item}:{src}->{new}\n"));
        }
        if let Some(err) = &self.error {
            out.push_str(&format!("error={err}\n"));
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Parsing the vault panel's report oracle (the shared connection).
// ---------------------------------------------------------------------------

/// A key/value line from the vault report (or any `k=v` report).
fn field<'a>(report: &'a str, key: &str) -> Option<&'a str> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
}

/// The item lock label from a vault report `item=...;...;lock=..` line.
fn lock_of_item_line(line: &str) -> String {
    line.split(';')
        .find(|p| p.starts_with("lock="))
        .map(|p| p["lock=".len()..].to_string())
        .unwrap_or_else(|| "free".to_string())
}

/// Mirror the vault panel's connection facts into this panel's state from the
/// vault report the vault panel publishes each frame. Called on first frame
/// and before every action so history and vault always agree.
fn sync_from_vault(ctx: &egui::Context, st: &mut HistoryState) {
    let vrep = vault::report(ctx);
    st.address = field(&vrep, "address").unwrap_or("").to_string();
    st.connected = field(&vrep, "connected") == Some("true");
    st.holder = field(&vrep, "holder").unwrap_or("").to_string();
    st.items = vrep
        .lines()
        .filter_map(|l| {
            l.strip_prefix("item=").and_then(|rest| {
                rest.split_once(';')
                    .map(|(name, _)| (name.to_string(), lock_of_item_line(l)))
            })
        })
        .collect();
    let working = field(&vrep, "working_item").map(|s| s.to_string());
    if !st.defaulted_item {
        if let Some(w) = working {
            if w.is_empty() || st.has_item(&w) {
                st.item = w;
                st.defaulted_item = true;
            } else if let Some((first, _)) = st.items.first() {
                st.item = first.clone();
                st.defaulted_item = true;
            }
        } else if let Some((first, _)) = st.items.first() {
            st.item = first.clone();
            st.defaulted_item = true;
        }
        // else: the catalogue is not loaded yet; retry next frame.
    }
}

// ---------------------------------------------------------------------------
// Vault-facing actions (single code path; buttons and tests both drive these).
// ---------------------------------------------------------------------------

/// Refresh the revision list for `st.item` through the adapter. On success the
/// cache is replaced and `last_fetch`/`stale` update; on failure (vault
/// unreachable) the cache is KEPT and `stale` is set, so the honest cached
/// metadata state stays on screen.
fn refresh_on(st: &HistoryState) -> HistoryState {
    let mut st = st.clone();
    st.error = None;
    if st.address.is_empty() || !st.connected {
        st.stale = true;
        st.error = Some(if st.address.is_empty() {
            "no vault connected: connect through the Vault panel first".to_string()
        } else {
            st.stale_line()
        });
        return st;
    }
    let mut adapter = match PdmAdapter::new(&st.address) {
        Ok(a) => a,
        Err(e) => {
            st.stale = true;
            st.error = Some(format!("cannot bind the PDM client: {e}"));
            return st;
        }
    };
    match adapter.revisions(&st.item) {
        Ok(list) => {
            st.revisions = list
                .into_iter()
                .map(|r| RevRow {
                    number: r.number,
                    created_at: r.created_at,
                    created_by: r.created_by,
                    size: r.files.first().map(|f| f.size).unwrap_or(0),
                    digest: r
                        .files
                        .first()
                        .map(|f| f.blob_sha256.clone())
                        .unwrap_or_default(),
                    state: r.state,
                })
                .collect();
            if let Some(sel) = &st.selected {
                if !st.revisions.iter().any(|r| &r.number == sel) {
                    st.selected = None;
                }
            }
            st.last_fetch = Some(utc_rfc3339_now());
            st.stale = false;
        }
        Err(e) => {
            st.stale = true;
            st.error = Some(format!("{} ({e})", st.stale_line()));
        }
    }
    st
}

/// Select which item's history to show (test seam + chip click).
fn select_item_on(st: &HistoryState, name: &str) -> HistoryState {
    let mut st = st.clone();
    st.item = name.to_string();
    st.selected = None;
    st.preview = None;
    refresh_on(&st)
}

/// Read-only preview of `rev`: fetch the revision's bytes live through the
/// adapter and report size + digest + a format note. It NEVER writes to the
/// working document and NEVER marks anything dirty (the panel state at large
/// stays untouched except the preview field).
fn preview_on(st: &HistoryState, rev: &str) -> HistoryState {
    let mut st = st.clone();
    st.error = None;
    if st.address.is_empty() || !st.connected {
        st.error = Some(
            "preview unavailable: the vault is unreachable. Showing cached metadata only."
                .to_string(),
        );
        return st;
    }
    let mut adapter = match PdmAdapter::new(&st.address) {
        Ok(a) => a,
        Err(e) => {
            st.error = Some(format!("cannot bind the PDM client: {e}"));
            return st;
        }
    };
    match adapter.open_from_pdm_at(&st.item, rev) {
        Ok(file) => {
            let note = match file.format.as_str() {
                "oepdoc" | "oep-geo" => match std::str::from_utf8(&file.bytes) {
                    Ok(text) => match oep_import::Document::from_json_pretty(text) {
                        Ok(doc) => format!(
                            "oepdoc part '{}' (read-only preview; open document unchanged)",
                            doc.parts.first().map(|p| p.name.as_str()).unwrap_or("-"),
                        ),
                        Err(_) => "oepdoc (read-only preview; open document unchanged)".to_string(),
                    },
                    Err(_) => "oepdoc (read-only preview; open document unchanged)".to_string(),
                },
                other => format!(
                    "{other} (read-only preview, {} bytes; open document unchanged)",
                    file.bytes.len()
                ),
            };
            st.preview = Some(Preview {
                rev: file.rev.clone(),
                size: file.bytes.len() as u64,
                digest: file.blob_sha256,
                note,
            });
            st.error = None;
        }
        Err(e) => {
            st.error = Some(format!("cannot open revision {rev} read-only: {e}"));
        }
    }
    st
}

/// Resolve an item name to its server item id through the catalogue (the same
/// resolution the vault panel gets from its row id).
fn resolve_item_id(adapter: &mut PdmAdapter, name: &str) -> Result<String, String> {
    let list = adapter.catalogue(None).map_err(|e| e.to_string())?;
    list.into_iter()
        .find(|i| i.name == name)
        .map(|i| i.id)
        .ok_or_else(|| format!("item {name} not in the vault catalogue"))
}

/// Begin the restore flow: open the confirmation dialog (does not touch the
/// vault yet).
fn request_restore_on(st: &HistoryState) -> HistoryState {
    let mut st = st.clone();
    if st.selected.is_none() {
        st.error = Some("select a revision to restore".to_string());
        return st;
    }
    st.confirm_open = true;
    st.error = None;
    st
}

/// Cancel the confirmation dialog.
fn cancel_restore_on(st: &HistoryState) -> HistoryState {
    let mut st = st.clone();
    st.confirm_open = false;
    st
}

/// Confirm the restore. Publishes the SELECTED revision's bytes as a NEW
/// revision on top through `save_revisions_to_pdm` (history is never
/// rewritten), then refreshes the list and records the new revision number.
///
/// Lock gate mirrors the vault panel's check-in: if the item is locked by
/// someone else the acquire refuses and NAMES the holder; if we already hold
/// it (the vault panel bookkeeps our working-set lock) we publish without
/// re-acquiring, so the vault panel's token is never clobbered.
fn confirm_restore_on(st: &HistoryState) -> HistoryState {
    let mut st = st.clone();
    st.confirm_open = false;
    st.error = None;
    let Some(rev) = st.selected.clone() else {
        st.error = Some("select a revision to restore".to_string());
        return st;
    };
    if st.address.is_empty() || !st.connected || st.stale {
        st.error = Some(format!("restore refused: {}", st.stale_line()));
        return st;
    }
    let mut adapter = match PdmAdapter::new(&st.address) {
        Ok(a) => a,
        Err(e) => {
            st.error = Some(format!("cannot bind the PDM client: {e}"));
            return st;
        }
    };

    // Lock gate: publish requires the working-set lock (like check-in). The
    // vault report tells us if we (as this client) already hold it.
    let lock = st.item_lock(&st.item);
    let mut acquired_lock: Option<(String, String)> = None; // (server id, token)
    if lock != "you" {
        let id = match resolve_item_id(&mut adapter, &st.item) {
            Ok(id) => id,
            Err(e) => {
                st.error = Some(format!("restore of {} refused: {e}", st.item));
                return st;
            }
        };
        match PdmClient::new(&st.address) {
            Ok(client) => match client.acquire_lock(
                &id,
                &LockAcquireRequest {
                    holder: st.holder.clone(),
                },
            ) {
                Ok(view) => acquired_lock = Some((id, view.token.clone())),
                Err(e) => {
                    let holder = extract_holder_from_conflict(&e.to_string())
                        .unwrap_or_else(|| "another user".to_string());
                    st.error = Some(format!(
                        "restore of {} refused: lock conflict: already held by {holder}",
                        st.item
                    ));
                    return st;
                }
            },
            Err(e) => {
                st.error = Some(format!("cannot bind the PDM client: {e}"));
                return st;
            }
        }
    }

    // Fetch the source revision's bytes live, then publish them as a NEW
    // revision on top (never rewriting revision `rev` itself).
    let file = match adapter.open_from_pdm_at(&st.item, &rev) {
        Ok(f) => f,
        Err(e) => {
            if let Some((id, token)) = &acquired_lock {
                let _ = PdmClient::new(&st.address).and_then(|c| {
                    c.release_lock(
                        id,
                        &LockReleaseRequest {
                            token: token.clone(),
                        },
                    )
                });
            }
            st.error = Some(format!("cannot read revision {rev} for restore: {e}"));
            return st;
        }
    };
    let saved = match adapter.save_revisions_to_pdm(
        &st.item,
        &file.filename,
        &file.format,
        file.bytes,
        &format!("restore revision {rev}"),
    ) {
        Ok(s) => s,
        Err(e) => {
            if let Some((id, token)) = &acquired_lock {
                let _ = PdmClient::new(&st.address).and_then(|c| {
                    c.release_lock(
                        id,
                        &LockReleaseRequest {
                            token: token.clone(),
                        },
                    )
                });
            }
            st.error = Some(format!("restore of {} failed: {e}", st.item));
            return st;
        }
    };

    // Working-set teardown: release only the lock WE acquired for this
    // publish (a lock the vault panel holds is left alone).
    if let Some((id, token)) = &acquired_lock {
        let _ = PdmClient::new(&st.address).and_then(|c| {
            c.release_lock(
                id,
                &LockReleaseRequest {
                    token: token.clone(),
                },
            )
        });
    }

    st.restored = Some((st.item.clone(), rev, saved.revision.clone()));
    st = refresh_on(&st);
    st.confirm_open = false;
    st.selected = Some(saved.revision);
    st
}

/// Pull the holder name out of the server's `lock conflict` message
/// (`lock already held by <holder> ...`), for the refusal quote.
fn extract_holder_from_conflict(msg: &str) -> Option<String> {
    let marker = "held by ";
    let idx = msg.find(marker)?;
    let rest = &msg[idx + marker.len()..];
    let end = rest.find(['.', '(', ',', ' ', '\n']).unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

/// RFC 3339 UTC timestamp from the wall clock (stdlib-only, deterministic
/// shape; used for the stale line and the last-fetch oracle).
fn utc_rfc3339_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let (hh, mm, ss) = (day_secs / 3600, (day_secs % 3600) / 60, day_secs % 60);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Days-since-epoch to (year, month, day) - Howard Hinnant's civil calendar.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ---------------------------------------------------------------------------
// Context store plumbing (the vault panel + every other panel's pattern).
// ---------------------------------------------------------------------------

fn read_state(ctx: &egui::Context) -> HistoryState {
    ctx.data(|d| d.get_temp(egui::Id::unique(HISTORY_STATE_KEY)))
        .unwrap_or_default()
}

fn write_state(ctx: &egui::Context, state: &HistoryState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(HISTORY_STATE_KEY), state.clone()));
    ctx.data_mut(|d| d.insert_temp::<String>(egui::Id::unique(HISTORY_REPORT_KEY), state.report()));
}

/// The UI-G2 oracle report, read back through the same `egui::Context` the app
/// renders into. Called by the acceptance tests.
#[allow(dead_code)]
pub fn report(ctx: &egui::Context) -> String {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique(HISTORY_REPORT_KEY)))
        .unwrap_or_default()
}

/// Is the history panel currently open?
#[allow(dead_code)]
pub fn is_open(ctx: &egui::Context) -> bool {
    read_state(ctx).open
}

/// Select the item to show history for (test seam; the same path a chip click
/// drives).
#[allow(dead_code)]
pub fn select_item(ctx: &egui::Context, name: &str) {
    let mut st = read_state(ctx);
    sync_from_vault(ctx, &mut st);
    st = select_item_on(&st, name);
    write_state(ctx, &st);
}

/// Refresh the revision list (test seam; the same `refresh_on` the Refresh
/// button drives).
#[allow(dead_code)]
pub fn refresh(ctx: &egui::Context) {
    let mut st = read_state(ctx);
    sync_from_vault(ctx, &mut st);
    st = refresh_on(&st);
    write_state(ctx, &st);
}

/// Select a revision row (test seam).
#[allow(dead_code)]
pub fn select_rev(ctx: &egui::Context, rev: &str) {
    let mut st = read_state(ctx);
    st.selected = Some(rev.to_string());
    write_state(ctx, &st);
}

/// Open a revision read-only (test seam; the Preview button path).
#[allow(dead_code)]
pub fn preview(ctx: &egui::Context, rev: &str) {
    let mut st = read_state(ctx);
    sync_from_vault(ctx, &mut st);
    st = preview_on(&st, rev);
    write_state(ctx, &st);
}

/// Ask for a restore (test seam; opens the confirmation dialog).
#[allow(dead_code)]
pub fn request_restore(ctx: &egui::Context) {
    let mut st = read_state(ctx);
    st = request_restore_on(&st);
    write_state(ctx, &st);
}

/// Confirm a restore (test seam; the Confirm button path).
#[allow(dead_code)]
pub fn confirm_restore(ctx: &egui::Context) {
    let mut st = read_state(ctx);
    sync_from_vault(ctx, &mut st);
    st = confirm_restore_on(&st);
    write_state(ctx, &st);
}

/// Reset to a fresh state (test seam).
#[allow(dead_code)]
pub fn reset_state(ctx: &egui::Context) {
    write_state(ctx, &HistoryState::default());
}

/// Open the panel (test seam; the user uses the History toggle or Ctrl+Shift+H).
#[allow(dead_code)]
pub fn open_panel(ctx: &egui::Context) {
    let mut st = read_state(ctx);
    st.open = true;
    write_state(ctx, &st);
}

// ---------------------------------------------------------------------------
// First-frame sync and per-frame show.
// ---------------------------------------------------------------------------

/// Draw the history panel layer on the shell: the overlay when open, plus a
/// persistent "History" toggle button beside the vault toggle (top-right) and
/// the same status readout discipline as the vault panel.
pub fn show(ctx: &egui::Context, app: &mut App) {
    let _ = app;
    let mut state = read_state(ctx);

    if !state.initialized {
        state.initialized = true;
        sync_from_vault(ctx, &mut state);
    }

    // Ctrl+Shift+H (or Ctrl/Cmd+Shift+H) toggles the panel.
    let toggle = ctx.input_mut(|i| {
        i.consume_key(
            egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
            egui::Key::H,
        ) || i.consume_key(
            egui::Modifiers::CTRL.plus(egui::Modifiers::SHIFT),
            egui::Key::H,
        )
    });
    if toggle {
        state.open = !state.open;
    }

    if history_toggle(ctx, &state) {
        state.open = !state.open;
    }

    if state.open {
        // Re-sync connection facts from the vault report every frame so the
        // item chips, address and connected state stay live as the vault panel
        // changes them; the default item is chosen only once.
        sync_from_vault(ctx, &mut state);
        // Auto-load the revision list once an item is known and only if not
        // already loaded, so the listing appears without a manual Refresh.
        // Offline it is honest: refresh_on keeps the cached metadata and sets
        // `stale`.
        if !state.auto_loaded && !state.item.is_empty() {
            state.auto_loaded = true;
            if !state.address.is_empty() {
                state = refresh_on(&state);
            }
        }
        overlay(ctx, &mut state);
    }

    write_state(ctx, &state);
}

/// The always-visible "History" toggle button (top-right, just below the vault
/// toggle). Returns whether it was clicked this frame.
fn history_toggle(ctx: &egui::Context, state: &HistoryState) -> bool {
    let mut clicked = false;
    egui::Area::new(egui::Id::unique("ui_g2_history_toggle"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-10.0, 30.0))
        .fade_in(false)
        .show(ctx, |ui| {
            let label = if state.open {
                "Close history"
            } else {
                "History"
            };
            if ui.button(label).clicked() {
                clicked = true;
            }
        });
    clicked
}

/// The buttons/fields this frame's overlay wants to act on (collected inside
/// the paint closure, applied after it so the context can be re-borrowed).
#[derive(Default)]
struct OverlayClicks {
    refresh: bool,
    dismiss: bool,
    select_item: Option<String>,
    select_rev: Option<String>,
    preview: Option<String>,
    restore: bool,
    confirm_restore: bool,
    cancel_restore: bool,
    /// UI-H5 UI-ONBOARDING: the "no revision history" empty state offers the
    /// one action that fills it - open the vault panel to check in.
    open_vault: bool,
}

/// The vault overlay's half-width (the vault panel centers a 640-wide overlay;
/// this panel sits immediately to its left, hence the offset).
const VAULT_HALF_WIDTH: f32 = 320.0;

/// Draw the open history panel (a self-contained `egui::Area` beside the vault
/// overlay, never a native panel).
fn overlay(ctx: &egui::Context, state: &mut HistoryState) {
    let mut clicks = OverlayClicks::default();

    egui::Area::new(egui::Id::unique("ui_g2_history_panel"))
        .order(egui::Order::Foreground)
        .anchor(
            egui::Align2::CENTER_TOP,
            egui::vec2(-(VAULT_HALF_WIDTH + HISTORY_WIDTH / 2.0 + 10.0), 80.0),
        )
        .constrain(true)
        .fade_in(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(HISTORY_WIDTH);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::heading(
                            theme::mode_of(ui),
                            crate::app::panels::i18n::t(ui.ctx(), "History"),
                        ));
                        ui.separator();
                        let conn = if state.address.is_empty() {
                            "no vault connected".to_string()
                        } else if state.connected {
                            "connected".to_string()
                        } else {
                            "disconnected".to_string()
                        };
                        ui.label(egui::RichText::new(conn).monospace());
                    });
                    ui.add_space(6.0);

                    // ---- Stale / error surface ----
                    if state.stale {
                        let p = oep_ui_theme::Palette::resolve(theme::mode_of(ui));
                        egui::Frame::new()
                            .fill(p.surface_raised)
                            .stroke(egui::Stroke::new(1.0, p.danger))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(state.stale_line())
                                        .monospace()
                                        .color(p.danger),
                                );
                            });
                    }
                    if let Some(err) = state.error.clone() {
                        let p = oep_ui_theme::Palette::resolve(theme::mode_of(ui));
                        ui.add_space(4.0);
                        egui::Frame::new()
                            .fill(p.surface_raised)
                            .stroke(egui::Stroke::new(1.0, p.danger))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(&err).monospace().color(p.danger));
                                ui.add_space(4.0);
                                if ui
                                    .button(crate::app::panels::i18n::t(ui.ctx(), "Dismiss"))
                                    .clicked()
                                {
                                    clicks.dismiss = true;
                                }
                            });
                    }
                    ui.add_space(4.0);

                    // ---- Item selector (chips): "for the open or selected
                    // vault item" - pick any catalogue item, default the open
                    // working doc. ----
                    ui.horizontal(|ui| {
                        ui.label(crate::app::panels::i18n::t(ui.ctx(), "item:"));
                        ui.scope_builder(egui::UiBuilder::new().id_salt(ITEM_CHIP_ROW_ID), |ui| {
                            if state.items.is_empty() {
                                ui.label(
                                    egui::RichText::new(crate::app::panels::i18n::t(
                                        ui.ctx(),
                                        "(connect through the Vault panel)",
                                    ))
                                    .weak(),
                                );
                            }
                            let items = state.items.clone();
                            for (name, _) in items {
                                let selected = state.item == name;
                                if ui.selectable_label(selected, &name).clicked() {
                                    clicks.select_item = Some(name);
                                }
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("showing: {}", state.item)).weak());
                        if ui
                            .button(crate::app::panels::i18n::t(ui.ctx(), "Refresh"))
                            .clicked()
                        {
                            clicks.refresh = true;
                        }
                    });
                    ui.add_space(4.0);

                    // ---- Revision list ----
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(theme::heading(
                            theme::mode_of(ui),
                            format!("Revisions ({}):", state.revisions.len()),
                        ));
                    });
                    egui::ScrollArea::vertical()
                        .id_salt(REV_LIST_ID)
                        .max_height(REVS_HEIGHT)
                        .show(ui, |ui| {
                            if state.revisions.is_empty() && !state.stale {
                                // UI-H5 UI-ONBOARDING: the "no revision
                                // history" empty state. Revision history says
                                // what the surface is for and offers the ONE
                                // action that fills it (a document's first
                                // revision - via the Vault panel check-in).
                                let p = oep_ui_theme::Palette::resolve(theme::mode_of(ui));
                                egui::Frame::new()
                                    .fill(p.surface_raised)
                                    .stroke(egui::Stroke::new(1.0, p.accent))
                                    .corner_radius(egui::CornerRadius::same(4))
                                    .inner_margin(egui::Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.set_width(HISTORY_WIDTH - 24.0);
                                        ui.label(
                                            theme::heading(
                                                theme::mode_of(ui),
                                                "No revision history yet",
                                            )
                                            .size(12.0),
                                        );
                                        ui.label(
                                            egui::RichText::new(
                                                "Every check-in creates a revision you can open \
                                                 and restore later. The first revision comes from \
                                                 the Vault panel's check-in.",
                                            )
                                            .weak()
                                            .size(11.0),
                                        );
                                        ui.add_space(4.0);
                                        if ui
                                            .add_sized(
                                                [240.0, 24.0],
                                                egui::Button::new(
                                                    egui::RichText::new(
                                                        crate::app::panels::i18n::t(
                                                            ui.ctx(),
                                                            "Open the Vault panel",
                                                        ),
                                                    )
                                                    .size(11.0),
                                                ),
                                            )
                                            .on_hover_text(
                                                "Open the Vault panel to check in and create the \
                                                 first revision",
                                            )
                                            .clicked()
                                        {
                                            clicks.open_vault = true;
                                        }
                                    });
                            }
                            let rows = state.revisions.clone();
                            for row in &rows {
                                let selected = state.selected.as_deref() == Some(&row.number);
                                let p = oep_ui_theme::Palette::resolve(theme::mode_of(ui));
                                egui::Frame::new()
                                    .fill(if selected { p.accent } else { p.surface_raised })
                                    .corner_radius(egui::CornerRadius::same(4))
                                    .inner_margin(egui::Margin::same(6))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let head = if selected {
                                                theme::on_accent(
                                                    theme::mode_of(ui),
                                                    format!("rev {}", row.number),
                                                )
                                            } else {
                                                theme::heading(
                                                    theme::mode_of(ui),
                                                    format!("rev {}", row.number),
                                                )
                                            };
                                            let head = ui.button(head);
                                            if head.clicked() {
                                                clicks.select_rev = Some(row.number.clone());
                                            }
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} by {}{} · {} B · {}",
                                                    row.created_at,
                                                    row.created_by,
                                                    suffix_state(&row.state),
                                                    row.size,
                                                    short_digest(&row.digest, 16),
                                                ))
                                                .small()
                                                .weak(),
                                            );
                                        });
                                        ui.label(
                                            egui::RichText::new(format!("sha256 {}", row.digest))
                                                .monospace()
                                                .small()
                                                .weak(),
                                        );
                                        if selected {
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .button(format!(
                                                        "Preview revision {}",
                                                        row.number
                                                    ))
                                                    .clicked()
                                                {
                                                    clicks.preview = Some(row.number.clone());
                                                }
                                                if ui
                                                    .button(format!(
                                                        "Restore revision {}",
                                                        row.number
                                                    ))
                                                    .clicked()
                                                {
                                                    clicks.select_rev = Some(row.number.clone());
                                                    clicks.restore = true;
                                                }
                                            });
                                        }
                                    });
                                ui.add_space(4.0);
                            }
                        });

                    // ---- Read-only preview block ----
                    if let Some(pv) = state.preview.clone() {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.label(theme::heading(
                            theme::mode_of(ui),
                            format!("Preview revision {}", pv.rev),
                        ));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} bytes · sha256 {}\n{}",
                                pv.size, pv.digest, pv.note
                            ))
                            .monospace()
                            .small(),
                        );
                    }

                    // ---- Restore result / checks ----
                    if let Some((item, src, new)) = state.restored.clone() {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "restored: {item} revision {src} bytes published as NEW \
                                 revision {new} (history was not rewritten)"
                            ))
                            .monospace()
                            .small(),
                        );
                    }

                    // ---- Restore confirmation (a pinned block inside the
                    // history panel; a modal-style confirmation that names the
                    // source revision and states a NEW revision is published on
                    // top, with Confirm and Cancel). ----
                    if state.confirm_open {
                        restore_confirmation(ui, state, &mut clicks);
                    }
                });
            });
        });

    // ---- Restore confirmation is drawn inline inside the panel above (a
    // pinned block); nothing more to draw here. ----

    // Escape closes the panel (but not the confirmation).
    if !state.confirm_open
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        state.open = false;
    }

    *state = compose(ctx, state.clone(), clicks);
}

/// The restore confirmation block: names the source revision and states that
/// a NEW revision will be published on top (history is never rewritten). The
/// new revision number cannot be quoted here - it is server-assigned after the
/// publish - so the block says exactly what the card requires it to say
/// before the fact, and the post-restore line names it after.
fn restore_confirmation(ui: &mut egui::Ui, state: &HistoryState, clicks: &mut OverlayClicks) {
    let Some(rev) = state.selected.clone() else {
        return;
    };
    ui.add_space(6.0);
    ui.separator();
    let p = oep_ui_theme::Palette::resolve(theme::mode_of(ui));
    egui::Frame::new()
        .fill(p.surface_raised)
        .stroke(egui::Stroke::new(1.0, p.accent))
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(HISTORY_WIDTH - 20.0);
            ui.label(theme::heading(
                theme::mode_of(ui),
                crate::app::panels::i18n::t(ui.ctx(), "Restore confirmation"),
            ));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!(
                    "Restore revision {rev} of '{}'?\n\n\
                     This publishes the bytes of revision {rev} as a NEW revision on top. \
                     History is never rewritten: revision {rev} stays as it is, and the \
                     vault assigns the new revision number after the publish.",
                    state.item
                ))
                .weak(),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .button(crate::app::panels::i18n::t(ui.ctx(), "Confirm restore"))
                    .clicked()
                {
                    clicks.confirm_restore = true;
                }
                if ui
                    .button(crate::app::panels::i18n::t(ui.ctx(), "Cancel"))
                    .clicked()
                {
                    clicks.cancel_restore = true;
                }
            });
        });
}

/// Fold one frame's interactions into a caller-owned copy of the state,
/// writing the result to the context store so the oracle is fresh immediately.
fn compose(ctx: &egui::Context, mut w: HistoryState, clicks: OverlayClicks) -> HistoryState {
    if clicks.dismiss {
        w.error = None;
    }
    if clicks.open_vault {
        // The "no revision history" empty state's ONE action: open the vault
        // panel so the user can check in and create the first revision.
        super::vault::open_panel(ctx);
    }
    if let Some(name) = clicks.select_item {
        w = select_item_on(&w, &name);
    }
    if clicks.refresh {
        w = refresh_on(&w);
    }
    if let Some(rev) = clicks.select_rev {
        w.selected = Some(rev);
    }
    if let Some(rev) = clicks.preview {
        w = preview_on(&w, &rev);
    }
    if clicks.restore {
        w = request_restore_on(&w);
    }
    if clicks.cancel_restore {
        w = cancel_restore_on(&w);
    }
    if clicks.confirm_restore {
        // The confirmation dialog named the source revision and the fact that
        // a new revision will be created; now publish through the adapter.
        w = confirm_restore_on(&w);
    }
    write_state(ctx, &w);
    w
}

/// A state suffix shown after the author (`(released)`, `(working)`, ...).
fn suffix_state(state: &str) -> String {
    if state.is_empty() || state == "working" {
        String::new()
    } else {
        format!(" ({state})")
    }
}

/// The first `n` hex chars of a digest, for the row summary (the full digest
/// is on its own line).
fn short_digest(digest: &str, n: usize) -> String {
    if digest.len() <= n {
        digest.to_string()
    } else {
        format!("{}..", &digest[..n])
    }
}
