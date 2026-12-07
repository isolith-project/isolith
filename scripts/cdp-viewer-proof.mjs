#!/usr/bin/env node
// WEB-VIEWER-SPIKE proof driver. Launches a dedicated headless Chrome, serves
// docs-site/ over 127.0.0.1 (positive control: the Network domain must record
// the initial document request), injects a dropped STL exactly like a user
// drag-and-drop (File -> DataTransfer -> drop event on the dropzone), then
// proves from the DevTools Network log:
//   1. zero network requests after the initial page load,
//   2. the mesh renders (HUD triangle count / js heap + screenshot),
//   3. measured first-render time.
//
// Usage: node scripts/cdp-viewer-proof.mjs <path-to-viewer.html> <path-to.stl> <outdir>
// Node 22+ (global WebSocket). Outputs outdir/har.json and outdir/viewer.png.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdirSync, writeFileSync, readFileSync, rmSync, statSync, createReadStream } from "node:fs";
import { basename, dirname, join } from "node:path";

const [viewerHtml, stlPath, outDir] = process.argv.slice(2);
if (!viewerHtml || !stlPath || !outDir) {
  console.error("usage: cdp-viewer-proof.mjs <viewer.html> <model.stl> <outdir>");
  process.exit(2);
}
mkdirSync(outDir, { recursive: true });
const chromePath = process.env.CHROME_BIN || "/usr/bin/google-chrome";
const port = 9333 + Math.floor(Math.random() * 400);
const userData = join(outDir, "chrome-profile");
rmSync(userData, { recursive: true, force: true });

// Serve the docs-site dir over localhost so the Network domain records a real
// (positive-control) request for the initial document, then must record
// nothing for the drop+render. Same bytes as file:// would see, no external
// network involved (127.0.0.1 only, works fully offline).
const docRoot = dirname(viewerHtml);
const httpPort = port + 1;
const server = createServer((req, res) => {
  const pathname = decodeURIComponent(new URL(req.url, "http://127.0.0.1").pathname);
  let rel = pathname === "/" ? "index.html" : pathname.slice(1);
  const target = join(docRoot, rel);
  if (!target.startsWith(docRoot)) { res.writeHead(403); res.end("forbidden"); return; }
  try {
    const st = statSync(target);
    res.writeHead(200, { "content-type": "text/html; charset=utf-8", "content-length": st.size });
    createReadStream(target).pipe(res);
  } catch {
    res.writeHead(404); res.end("not found");
  }
});
await new Promise((res) => server.listen(httpPort, "127.0.0.1", res));

function cdpCall(ws, id, method, params = {}) {
  ws.send(JSON.stringify({ id, method, params }));
}
function sleep(ms) { return new Promise((r) => setTimeout(r, ms)); }

async function main() {
  const chrome = spawn(chromePath, [
    "--headless=new",
    "--disable-gpu", // cpu rasterizer + canvas headless
    "--no-sandbox",
    "--disable-dev-shm-usage",
    "--autoplay-policy=no-user-gesture-required",
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${userData}`,
    "about:blank",
  ], { stdio: "ignore" });

  // wait for the devtools endpoint
  let target = null;
  for (let i = 0; i < 50 && !target; i++) {
    await sleep(200);
    try {
      const r = await fetch(`http://127.0.0.1:${port}/json/list`);
      const list = await r.json();
      target = list.find((t) => t.type === "page");
    } catch { /* not up yet */ }
  }
  if (!target) { console.error("no CDP target"); chrome.kill(); process.exit(1); }

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  console.error("cdp: connected");

  let nextId = 1;
  const pending = new Map();
  const events = [];
  // Tracking state filled by the single onmessage handler below (escaping the
  // values we need after close).
  let pageLoadedFlag = false;
  const requests = [];
  const rawNetwork = [];
  const pageConsole = [];
  const trackers = [];

  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    for (const t of trackers) t(msg);
    if (msg.id && pending.has(msg.id)) { pending.get(msg.id)(msg); pending.delete(msg.id); }
    else if (msg.method) events.push(msg);
  };
  const call = (method, params = {}) => new Promise((res) => {
    const id = nextId++;
    pending.set(id, res);
    cdpCall(ws, id, method, params);
  });
  // Interface used by the rest of the script to attach CDP listeners that are
  // guaranteed delivered (routed through the single onmessage above).
  const onCdp = (fn) => trackers.push(fn);

  // Network + console tracking (all via the single onmessage path).
  onCdp((m) => {
    if (m.method && m.method.startsWith("Network.")) rawNetwork.push({ method: m.method, params: m.params });
    if (m.method === "Page.loadEventFired") pageLoadedFlag = true;
    if (m.method === "Network.requestWillBeSent") {
      requests.push({
        after_page_load: pageLoadedFlag,
        method: m.params.request.method,
        url: m.params.request.url,
        timestamp: m.params.timestamp,
      });
    }
    if (m.method === "Runtime.consoleAPICalled") {
      pageConsole.push(m.params.args.map((a) => a.value ?? a.description));
    }
  });

  // Track all network activity via the single onmessage path (above).

  await call("Network.enable");
  await call("Page.enable");
  await call("DOM.enable");
  await call("Runtime.enable");
  console.error("cdp: domains enabled");
  const pageLoadedAfter = performance.now();
  const pageUrl = `http://127.0.0.1:${httpPort}/${basename(viewerHtml)}`;
  // Mark when navigation begins for an honest page-load delta.
  const loadWillResolve = new Promise((res) => {
    onCdp((m) => { if (m.method === "Page.loadEventFired") res(); });
  });
  const navWillBegin = performance.now();
  await call("Page.navigate", { url: pageUrl });
  await Promise.race([loadWillResolve, sleep(5000)]); // allow the page to load
  const pageLoadMsOuter = performance.now() - navWillBegin;
  // Authoritative in-page doc load time (Chrome navigation timing entry).
  const navTiming = await call("Runtime.evaluate", {
    expression: `(() => {
      const e = performance.getEntriesByType && performance.getEntriesByType('navigation')[0];
      if (!e) return null;
      return { domContentLoaded: e.domContentLoadedEventEnd, load: e.loadEventEnd, responseEnd: e.responseEnd, ms: Math.round(e.loadEventEnd - e.startTime) };
    })()`,
    returnByValue: true,
  });
  const pageNav = navTiming.result.result.value;
  const pageLoadMs = pageNav?.ms ?? pageLoadMsOuter;
  console.error("cdp: navigated", pageUrl, `pageLoadMs=${pageLoadMs.toFixed(0)}`);

  // Post-load counter: anything from here on is strictly "after page load".
  const postLoad = [];
  onCdp((m) => {
    if (m.method === "Network.requestWillBeSent") postLoad.push(m);
  });

  // Inject the STL exactly like a user drag-and-drop would: build a File from
  // the on-disk bytes and dispatch a real 'drop' event on the dropzone. This
  // exercises the identical acceptFile() path (dataTransfer.files -> File ->
  // arrayBuffer -> wasm parse -> render).
  const stlBytes = readFileSync(stlPath);
  const b64 = stlBytes.toString("base64");
  const inject = `
    (() => {
      const bin = atob('${b64}');
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      const f = new File([bytes], '${stlPath.split("/").pop()}', { type: 'model/stl' });
      const dt = new DataTransfer();
      dt.items.add(f);
      document.getElementById('dropzone').dispatchEvent(
        new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true })
      );
      return 'drop-dispatched';
    })()
  `;
  const dri = await call("Runtime.evaluate", { expression: inject, returnByValue: true });
  console.error("cdp: drop ->", dri.result.result.value);

  // wait for HUD to be populated (first frame appears)
  let hud = null;
  for (let i = 0; i < 80; i++) {
    await sleep(250);
    const r = await call("Runtime.evaluate", {
      expression: "document.getElementById('hud').textContent",
      returnByValue: true,
    });
    hud = r.result.result.value;
    if (hud && hud.includes("first frame")) break;
  }
  const renderDoneAt = performance.now();

  // grab stats + screenshot
  const stats = await call("Runtime.evaluate", {
    expression: `(() => {
      const h = document.getElementById('hud').textContent;
      return { hud: h };
    })()`,
    returnByValue: true,
  });
  const shot = await call("Page.captureScreenshot", { format: "png" });

  ws.close();
  chrome.kill();
  server.close();

  const postLoadRequests = postLoad.filter((r) => r.method === "Network.requestWillBeSent");
  const har = {
    viewer_html: viewerHtml,
    model_stl: stlPath,
    page_load_ms: pageLoadMs ? Math.max(0, pageLoadMs) : null,
    session_requests: requests,
    network_domain_events: rawNetwork.map((e) => e.method),
    requests_after_page_load: postLoad.length,
    render_done_ms_approx: renderDoneAt - pageLoadedAfter,
    hud: stats.result.result.value.hud,
  };
  writeFileSync(join(outDir, "har.json"), JSON.stringify(har, null, 2));
  writeFileSync(join(outDir, "viewer.png"), Buffer.from(shot.result.data, "base64"));

  console.log("=== WEB-VIEWER-SPIKE PROOF ===");
  console.log(JSON.stringify(har, null, 2));
  console.log("screenshot ->", join(outDir, "viewer.png"));
}

main().catch((e) => { console.error(e); process.exit(1); });
