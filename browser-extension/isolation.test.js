// Extension conflict-isolation tests: guarantees CX Downloader never conflicts
// with VPN extensions ("proxy"), other download managers ("downloads.ui",
// byExtensionId), extension webRequest traffic, or streaming page fetches.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const chromeManifest = JSON.parse(fs.readFileSync(__dirname + "/manifest.json", "utf8"));
const firefoxManifest = JSON.parse(fs.readFileSync(__dirname + "/manifest-firefox.json", "utf8"));
const bgSource = fs.readFileSync(__dirname + "/background.js", "utf8");
const bridgeSource = fs.readFileSync(__dirname + "/bridge.js", "utf8");
const hookSource = fs.readFileSync(__dirname + "/page-hook.js", "utf8");

test("manifests never request the proxy permission (zero VPN extension conflict)", () => {
  for (const [name, m] of [["chrome", chromeManifest], ["firefox", firefoxManifest]]) {
    const perms = m.permissions || [];
    const opt = m.optional_permissions || [];
    assert.ok(!perms.includes("proxy"), `${name} manifest must not request required proxy permission`);
    assert.ok(!opt.includes("proxy"), `${name} manifest must not request optional proxy permission`);
  }
});

test("Chromium keeps downloads.ui strictly opt-in via optional_permissions", () => {
  assert.ok(!(chromeManifest.permissions || []).includes("downloads.ui"));
  assert.ok((chromeManifest.optional_permissions || []).includes("downloads.ui"));
  assert.ok(typeof chromeManifest.key === "string" && chromeManifest.key.length > 100);
});

test("syncBrowserDownloadUI never touches Chrome download UI when optional permission is ungranted", async () => {
  const start = bgSource.indexOf("async function syncBrowserDownloadUI()");
  const end = bgSource.indexOf("function hostBlocked(", start);
  const calls = [];
  const api = {
    permissions: { contains: async () => false },
    runtime: { getManifest: () => chromeManifest },
    downloads: { setUiOptions: async (v) => calls.push(v) },
  };
  const R = require("./rank.js");
  const make = new Function("api", "settings", "DCRank", "hostOk", `${bgSource.slice(start, end)}; return syncBrowserDownloadUI;`);
  const sync = make(api, async () => ({ autoCapture: true, hideBrowserUI: false }), R, true);
  const res = await sync();
  assert.equal(res.supported, true);
  assert.equal(res.optional, true);
  assert.equal(res.hidden, false);
  assert.deepEqual(calls, []);
});

test("downloads initiated by other extensions are never intercepted or blocked", async () => {
  const calls = [];
  const handlers = {};
  const context = {
    console, Map, Object, Promise,
    settings: async () => ({ autoCapture: true, minSizeKB: 0 }),
    hostBlocked: () => false,
    freshSeen: () => false,
    skipped: () => false,
    typeAllowed: () => true,
    DCBridge: { browserContext: () => ({}) },
    sendToHost: async (...a) => { calls.push(["host", ...a]); return true; },
    syncBrowserDownloadUI: async () => {},
    setBadge: () => {},
    markSeen: (...a) => calls.push(["seen", ...a]),
    hostOk: true,
    lastFallbackError: "",
    api: {
      downloads: {
        pause: async (id) => calls.push(["pause", id]),
        cancel: async (id) => calls.push(["cancel", id]),
        erase: async (x) => calls.push(["erase", x]),
        resume: async (id) => calls.push(["resume", id]),
      },
    },
    chrome: {
      downloads: {
        download: (x, cb) => { calls.push(["fallback", x]); cb(); },
        onCreated: { addListener: (f) => (handlers.created = f) },
        onDeterminingFilename: { addListener: (f) => (handlers.filename = f) },
      },
      runtime: { id: "pgdhmfgefjnfijmlheboncdmfhcnoikk" },
    },
  };
  vm.createContext(context);
  vm.runInContext(
    bgSource.slice(
      bgSource.indexOf("async function performBrowserCapture("),
      bgSource.indexOf("// ---- popup / content-script messages ----")
    ),
    context
  );
  const otherExtItem = {
    id: 99,
    url: "https://example.com/vpn-profile.ovpn",
    filename: "vpn-profile.ovpn",
    byExtensionId: "some-other-vpn-or-exporter-extension",
  };
  const hold = handlers.filename(otherExtItem, () => calls.push(["suggest"]));
  assert.equal(hold, false, "must release onDeterminingFilename synchronously for other extensions");
  await vm.runInContext("captureBrowserDownload(" + JSON.stringify(otherExtItem) + ")", context);
  assert.deepEqual(calls, [], "must not pause, cancel, or hijack another extension's download");

  const blobItem = { id: 100, url: "blob:https://example.com/abc", filename: "export.json" };
  assert.equal(handlers.filename(blobItem, () => {}), false, "must not hold filename lock for blob URLs");
});

test("bridge ignores webRequest traffic initiated by VPNs or other extensions", () => {
  const listeners = {};
  const ev = (name) => ({ addListener: (f) => (listeners[name] = f) });
  const chrome = {
    runtime: {
      lastError: null,
      connectNative: () => ({ onMessage: { addListener() {} }, onDisconnect: { addListener() {} }, postMessage() {} }),
      sendNativeMessage: async () => ({ type: "ok" }),
    },
    webRequest: {
      onBeforeRequest: ev("before"),
      onSendHeaders: ev("headers"),
      onBeforeRedirect: ev("redirect"),
      onResponseStarted: ev("started"),
      OnSendHeadersOptions: { EXTRA_HEADERS: "extraHeaders" },
    },
  };
  const ctx = { chrome, console, setTimeout, clearTimeout, TextEncoder, URL, btoa: (s) => s, Date, Map, Set, Promise, Object, String, Array, Number, JSON, Uint8Array };
  vm.createContext(ctx);
  vm.runInContext(bridgeSource + "\nthis.DCBridge = DCBridge;", ctx);
  ctx.DCBridge.start("com.cx_downloader");

  listeners.before({ requestId: "ext1", tabId: 1, initiator: "chrome-extension://vpn-id", url: "https://vpn-api.example/config", method: "POST" });
  listeners.before({ requestId: "bg1", tabId: -1, url: "https://vpn-api.example/bg", method: "GET" });
  assert.equal(ctx.DCBridge.browserContext("https://vpn-api.example/config")._post, undefined);
  assert.equal(ctx.DCBridge.browserContext("https://vpn-api.example/bg").headers, undefined);
});

test("page-hook skips extension fetches, SSE streams, and keeps window.__dcPageHook non-enumerable", async () => {
  let cloned = 0;
  const timers = [];
  const window = {
    location: { origin: "https://site.example", hostname: "site.example" },
    postMessage() {},
    fetch: async (url) => ({
      type: url.includes("opaque") ? "opaque" : "basic",
      bodyUsed: false,
      status: 200,
      headers: { get: (k) => (k === "content-type" ? (url.includes("sse") ? "text/event-stream" : "application/json") : null) },
      clone: () => { cloned++; return { text: async () => '{"url":"https://cdn.example/a.mp4"}' }; },
    }),
  };
  const context = { window, history: {}, location: window.location, Object, Reflect, setTimeout: (fn) => { timers.push(fn); return timers.length; } };
  vm.createContext(context);
  vm.runInContext(hookSource, context);

  assert.ok(!Object.keys(window).includes("__dcPageHook"), "__dcPageHook should be non-enumerable");
  await window.fetch("chrome-extension://other-ext/data.json");
  await window.fetch("https://site.example/sse");
  await window.fetch("https://site.example/opaque");
  await new Promise((r) => setImmediate(r));
  assert.equal(cloned, 0, "must never clone extension, SSE stream, or opaque responses");
});

test("CWS_RESTRICTED mode strictly blocks YouTube hosts when enabled for Chrome Web Store", () => {
  const restrictedBg = bgSource.replace("const CWS_RESTRICTED = false;", "const CWS_RESTRICTED = true;");
  const fnSlice = restrictedBg.slice(
    restrictedBg.indexOf("const CWS_RESTRICTED = true;"),
    restrictedBg.indexOf("// Never observe, sniff")
  );
  const ctx = { URL };
  vm.createContext(ctx);
  vm.runInContext(fnSlice + "\nthis.check = isStoreRestrictedHost;", ctx);
  assert.equal(ctx.check("https://www.youtube.com/watch?v=dQw4w9WgXcQ"), true);
  assert.equal(ctx.check("https://youtu.be/dQw4w9WgXcQ"), true);
  assert.equal(ctx.check("https://rr1---sn.googlevideo.com/videoplayback"), true);
  assert.equal(ctx.check("https://example.com/archive.zip"), false);
  assert.equal(ctx.check("https://vimeo.com/123456"), false);
});

