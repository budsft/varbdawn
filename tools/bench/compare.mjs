// Runs inside the session that compare.sh starts. Measures and writes results.json and summary.md.
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";

const arg = (name, or) => { const i = process.argv.indexOf("--" + name); return i < 0 ? or : process.argv[i + 1]; };
const OUT = arg("out"), VARBDAWN = arg("varbdawn"), QUICK = process.argv.includes("--quick");
const APPS = arg("apps", "varbdawn,obsidian,logseq").split(",");
const FLATPAK = "com.logseq.Logseq";
const sleep = ms => new Promise(r => setTimeout(r, ms));
const now = () => performance.timeOrigin + performance.now();
const quantile = (v, p) => [...v].sort((a, b) => a - b)[Math.round(p * (v.length - 1))];
const median = v => quantile(v, 0.5);

// ---------------------------------------------------------------- notes
// Case: the note that opens first, and how many others are around it.
const CASES = {
  small: { name: "3 KB note", size: 3000, others: 0 },
  many: { name: "3 KB note among 1,000 others", size: 3000, others: 1000 },
  long: { name: "200 KB note", size: 200_000, others: 0 },
  huge: { name: "1 MB note", size: 1_000_000, others: 0 },
};
let seed = 7;
const rnd = n => (seed = (seed * 1103515245 + 12345) % 2147483648, Math.floor(seed / 65536) % n);
const WORDS = "river stone window paper garden winter signal copper letter morning engine shadow harbor simple quiet north table record margin village thread number travel yellow forest answer method sample corner bridge".split(" ");
const word = () => WORDS[rnd(WORDS.length)];
function sentence() {
  const w = Array.from({ length: 7 + rnd(9) }, word);
  if (rnd(4) === 0) w[2] = `**${w[2]}**`;
  if (rnd(7) === 0) w[4] = `*${w[4]}*`;
  if (rnd(8) === 0) w[5] = "`" + w[5] + "`";
  return w.join(" ").replace(/^[a-z]/, c => c.toUpperCase()) + ".";
}
const paragraph = () => Array.from({ length: 2 + rnd(4) }, sentence).join(" ");
function note(title, marker, size, links) {
  let s = `# ${title}\n\n${marker} ${paragraph()}\n\n`;
  for (let i = 1; s.length < size; i++) {
    s += `## Section ${i}\n\n${paragraph()}\n\n`;
    s += [() => `- ${sentence()}\n- ${sentence()}\n- ${sentence()}\n`, () => `- [ ] ${sentence()}\n- [x] ${sentence()}\n`,
          () => `> ${sentence()}\n`, () => "```sh\necho " + word() + "\n```\n"][i % 4]() + "\n";
    if (links.length && i % 2) s += `See [[${links[rnd(links.length)]}]].\n\n`;
  }
  return s;
}
function prepare(id) {
  const c = CASES[id], dir = `${OUT}/${id}`, write = (f, t) => { fs.mkdirSync(f.replace(/\/[^/]*$/, ""), { recursive: true }); fs.writeFileSync(f, t); };
  const others = Array.from({ length: c.others }, (_, i) => `Note ${String(i).padStart(4, "0")}`);
  const notes = { Start: note("Start", "MARKERONE", c.size, others), Second: note("Second", "MARKERTWO", 3000, []) };
  for (const o of others) notes[o] = note(o, "Plain", 1000 + rnd(4000), others);
  for (const [name, text] of Object.entries(notes)) {
    write(`${dir}/vault/${name}.md`, text);
    write(`${dir}/graph/pages/${name}.md`, text);
  }
  write(`${dir}/varbdawn/varbdawn/config.toml`, "window_width = 1200\nwindow_height = 850\ntheme = 1\n");
  // Obsidian opens the vault with the note in a tab, in Live Preview.
  write(`${dir}/obsidian/obsidian/obsidian.json`, JSON.stringify({ vaults: { "00000000000000aa": { path: `${dir}/vault`, ts: 1, open: true } }, updateDisabled: true }));
  const leaf = { id: "a1", type: "leaf", state: { type: "markdown", state: { file: "Start.md", mode: "source", source: false } } };
  write(`${dir}/vault/.obsidian/workspace.json`, JSON.stringify({ main: { id: "a3", type: "split", children: [{ id: "a2", type: "tabs", children: [leaf] }], direction: "vertical" }, active: "a1", lastOpenFiles: [] }));
  // Logseq opens the page instead of the journal.
  write(`${dir}/graph/logseq/config.edn`, '{:meta/version 1\n :preferred-format "Markdown"\n :default-home {:page "Start"}\n :feature/enable-journals? false}\n');
  fs.mkdirSync(`${dir}/graph/journals`);
  fs.mkdirSync(`${dir}/logseq`);
}

// ---------------------------------------------------------------- DevTools protocol (Obsidian, Logseq)
const targets = async port => { try { return await (await fetch(`http://127.0.0.1:${port}/json`)).json(); } catch { return []; } };
async function connect(url) {
  const ws = new WebSocket(url), waiting = new Map();
  let id = 0, closed = false;
  await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = fail; });
  ws.onmessage = m => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d); waiting.delete(d.id); };
  ws.onclose = () => { closed = true; for (const f of waiting.values()) f({ error: "closed" }); };
  const send = (method, params) => new Promise(ok => { if (closed) return ok({ error: "closed" }); waiting.set(++id, ok); ws.send(JSON.stringify({ id, method, params })); });
  return async expression => {
    const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, includeCommandLineAPI: true });
    if (r.error || r.result.exceptionDetails) throw new Error(JSON.stringify(r.error || r.result.exceptionDetails).slice(0, 300));
    return r.result.result.value;
  };
}
async function page(app, timeout = 60000) {
  for (const end = now() + timeout; now() < end; await sleep(10)) {
    const t = (await targets(UI[app].port)).find(t => t.type === "page" && UI[app].url.test(t.url));
    if (t) return connect(t.webSocketDebuggerUrl);
  }
  throw new Error(app + " has no window");
}

// ---------------------------------------------------------------- apps
const UI = {
  varbdawn: { click: [900, 330] },
  obsidian: { port: 9333, url: /obsidian\.md/, text: ".workspace-leaf.mod-active .cm-content", click: [1000, 400] },
  logseq: { port: 9334, url: /electron\.html/, text: "#main-content-container", click: [960, 460] },
};
const log = app => `${OUT}/logs/${app}.log`;

/// Start an app, or with `open` hand a running one another note.
function launch(app, id, { bench, wayland, open, inspect } = {}) {
  const dir = `${OUT}/${id}`, env = { ...process.env };
  if (wayland) env.WAYLAND_DEBUG = "client";
  let cmd;
  if (app === "varbdawn") {
    Object.assign(env, { XDG_CONFIG_HOME: `${dir}/varbdawn`, QT_FORCE_STDERR_LOGGING: "1" });
    cmd = [VARBDAWN, ...(bench ? ["--bench"] : []), open ?? `${dir}/vault/Start.md`];
  } else {
    const flags = open ? [open] : [`--remote-debugging-port=${UI[app].port}`, "--password-store=basic"];
    if (app === "obsidian") {
      env.XDG_CONFIG_HOME = `${dir}/obsidian`;
      cmd = ["obsidian", ...flags];
    } else {
      cmd = ["flatpak", "run", `--filesystem=${OUT}`, `--env=HOME=${dir}/logseq`, `--env=XDG_CONFIG_HOME=${dir}/logseq/.config`,
             ...(wayland ? ["--env=WAYLAND_DEBUG=client"] : []), FLATPAK, `--user-data-dir=${dir}/logseq/data`, ...(inspect ? ["--inspect=9335"] : []), ...flags];
    }
  }
  const err = bench ? "pipe" : fs.openSync(log(app) + (open ? ".open" : ""), "w");
  const t0 = now();
  return { t0, process: spawn(cmd[0], cmd.slice(1), { env, stdio: ["ignore", err, err] }) };
}

// Only processes of this session are ever looked at or stopped: those in its scope, and in the
// scopes of the Flatpak instances that its own runtime directory lists.
const SCOPE = "/sys/fs/cgroup" + fs.readFileSync("/proc/self/cgroup", "utf8").match(/^0::(.*)$/m)[1];
if (!/\/varbdawn-bench-\d+\.scope$/.test(SCOPE)) throw new Error("start this with compare.sh");
const members = scope => { try { return fs.readFileSync(`${scope}/cgroup.procs`, "utf8").split("\n").filter(Boolean); } catch { return []; } };
function instances() {
  try { return fs.readdirSync(`${process.env.XDG_RUNTIME_DIR}/.flatpak`).filter(i => /^\d+$/.test(i)); } catch { return []; }
}
function pids(app) {
  const scopes = [SCOPE, ...instances().map(i => SCOPE.replace(/[^/]+$/, `app-flatpak-${FLATPAK}-${i}.scope`))];
  return scopes.flatMap(members).filter(p => {
    try {
      const args = fs.readFileSync(`/proc/${p}/cmdline`, "utf8").split(/[\0 ]/), name = fs.readFileSync(`/proc/${p}/comm`, "utf8").trim();
      if (app === "varbdawn") return args[0] === VARBDAWN;
      if (app === "obsidian") return /^(electron|obsidian|chrome_crashpad)/.test(name);
      return name === "Logseq" || (/^(bwrap|zypak)/.test(name) && args.some(a => /logseq/i.test(a)));
    } catch { return false; }
  }).map(Number);
}
async function stop(app) {
  const all = sig => { for (const p of pids(app)) try { process.kill(p, sig); } catch {} };
  if (app === "logseq") try { execFileSync("flatpak", ["kill", FLATPAK], { stdio: "ignore" }); } catch {}
  else all("SIGTERM");
  for (let i = 0; i < 80 && pids(app).length; i++) await sleep(50);
  all("SIGKILL");
  await sleep(700);
}

/// When `marker` is on screen: in the page, inside the window, and two frames later.
async function visible(app, marker, timeout = 90000) {
  const js = `(() => {
    const e = document.querySelector(${JSON.stringify(UI[app].text)});
    if (!e || !e.textContent.includes("${marker}")) return 0;
    const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
    for (let n; n = w.nextNode();) {
      if (!n.data.includes("${marker}")) continue;
      const r = n.parentElement.getBoundingClientRect();
      if (r.width && r.height && r.top < innerHeight && getComputedStyle(n.parentElement).visibility !== "hidden")
        return new Promise(f => requestAnimationFrame(() => requestAnimationFrame(() => f(performance.timeOrigin + performance.now()))));
    }
    return 0;
  })()`;
  let run = await page(app, timeout);
  for (const end = now() + timeout; now() < end; await sleep(4)) {
    try {
      const t = await run(js);
      if (t) return { t, run };
    } catch { run = await page(app, 5000); } // it navigated
  }
  throw new Error(`${app}: the note did not show up`);
}

/// Logseq keeps its list of graphs itself, so add the test graph once through its own button.
async function addGraph(id) {
  launch("logseq", id, { inspect: true });
  const run = await page("logseq"), main = await connect((await targets(9335))[0].webSocketDebuggerUrl);
  await main(`(process.mainModule.require("electron").dialog.showOpenDialog = async () => ({ canceled: false, filePaths: [${JSON.stringify(`${OUT}/${id}/graph`)}] }), 1)`);
  const button = `[...document.querySelectorAll("label.action-input")].pop()`;
  for (let i = 0; i < 60 && !(await run(`!!${button}`)); i++) await sleep(500);
  await sleep(1500);
  await run(`${button}.click()`);
  await sleep({ small: 12000, long: 25000 }[id] ?? 60000); // indexing
}

// ---------------------------------------------------------------- measurements
async function start(app, id) {
  const { t0, process: p } = launch(app, id, { bench: app === "varbdawn" });
  if (app !== "varbdawn") return (await visible(app, "MARKERONE")).t - t0;
  let t, s = "";
  const read = d => { s += d; if (!t && s.includes("first frame")) t = now(); };
  p.stdout.on("data", read);
  p.stderr.on("data", read);
  await new Promise(r => p.on("close", r));
  return t - t0;
}
function usage(app) {
  const u = { uss: 0, pss: 0, cpu: 0 };
  for (const p of pids(app)) try {
    const st = fs.readFileSync(`/proc/${p}/stat`, "utf8").split(") ").pop().split(" ");
    u.cpu += (+st[11] + +st[12]) / 100;
    const m = fs.readFileSync(`/proc/${p}/smaps_rollup`, "utf8"), mb = k => +(m.match(new RegExp(`^${k}:\\s+(\\d+)`, "m"))?.[1] ?? 0) / 1024;
    u.uss += mb("Private_Clean") + mb("Private_Dirty");
    u.pss += mb("Pss");
  } catch {}
  return u;
}
async function idle(app, id) {
  launch(app, id);
  if (app !== "varbdawn") await visible(app, "MARKERONE");
  await sleep(15000);
  const a = usage(app), t = now();
  await sleep(20000);
  if (!a.uss) throw new Error("its processes were not found");
  return { uss: a.uss, pss: a.pss, idle: (usage(app).cpu - a.cpu) / ((now() - t) / 1000) * 100 };
}

// Frames an app has shown, from its WAYLAND_DEBUG log. Newer libwayland prints the UTC time of day,
// older ones microseconds modulo 2^32.
function frames(app) {
  const commits = [], windows = [];
  let clock = ms => ms % 86400000;
  for (const l of fs.readFileSync(log(app), "utf8").split("\n")) {
    const a = l.match(/^\[(\d+):(\d+):(\d+\.\d+)\]/), b = !a && l.match(/^\[\s*(\d+\.\d+)\]/);
    if (!a && !b) continue;
    if (b) clock = ms => Math.round(ms * 1000) % 4294967296 / 1000;
    const t = a ? (+a[1] * 3600 + +a[2] * 60 + +a[3]) * 1000 : +b[1];
    const c = l.match(/-> wl_surface[#@](\d+)\.commit\(/), w = l.match(/get_xdg_surface\(new id xdg_surface[#@]\d+, wl_surface[#@](\d+)\)/);
    if (c) commits.push([t, c[1]]);
    if (w) windows.push([t, w[1]]);
  }
  return { commits, windows, clock };
}
async function second(app) {
  const id = "small", file = `${OUT}/${id}/vault/Second.md`;
  launch(app, id, { wayland: app === "varbdawn" });
  if (app === "varbdawn") await sleep(2500);
  else { await visible(app, "MARKERONE"); await sleep(4000); }
  const { t0 } = launch(app, id, { open: { varbdawn: file, obsidian: `obsidian://open?path=${encodeURIComponent(file)}`, logseq: "logseq://graph/graph?page=Second" }[app] });
  if (app !== "varbdawn") return (await visible(app, "MARKERTWO", 20000)).t - t0;
  await sleep(1500);
  const { commits, windows, clock } = frames(app), w = windows.find(w => w[0] > clock(t0));
  return commits.filter(c => c[1] === w[1] && c[0] >= w[0])[1][0] - clock(t0); // the first one has no content yet
}
async function typing(app, id) {
  const file = `${OUT}/${id}/vault/Start.md`, before = fs.readFileSync(file), count = QUICK ? 24 : 80;
  launch(app, id, { wayland: true });
  const run = app === "varbdawn" ? null : (await visible(app, "MARKERONE")).run;
  await sleep(8000);
  const keys = execFileSync(`${OUT}/build/keys`, [...UI[app].click, count, 150].map(String)).toString().trim().split("\n").map(Number);
  await sleep(2500);
  const text = run ? await run(`document.activeElement.value || document.activeElement.innerText || ""`) : fs.readFileSync(file, "utf8");
  if (!text.includes("aeioustr".repeat(2))) throw new Error("the key presses did not arrive");
  const { commits, clock } = frames(app);
  const delays = keys.map(k => (commits.find(c => c[0] >= clock(k))?.[0] ?? NaN) - clock(k)).filter(d => d < 5000);
  await stop(app);
  fs.writeFileSync(file, before);
  return delays;
}

// ---------------------------------------------------------------- run
const results = [];
async function measure(test, app, id, f) {
  try {
    const r = { test, app, case: id, value: await f(), load: os.loadavg()[0] };
    results.push(r);
    console.log(test, app, id, JSON.stringify(Array.isArray(r.value) ? { median: median(r.value), p95: quantile(r.value, 0.95) } : r.value));
  } catch (e) {
    results.push({ test, app, case: id, error: String(e) });
    console.log(test, app, id, String(e));
  }
  await stop(app);
  fs.writeFileSync(`${OUT}/results.json`, JSON.stringify(results, null, 1));
}
const times = async (n, f) => { for (let i = 0; i < n; i++) for (const app of APPS) await f(app); }; // interleaved, so drift hits all alike

const ids = QUICK ? ["small", "long"] : Object.keys(CASES);
for (const id of ids) {
  prepare(id);
  if (APPS.includes("logseq")) await measure("setup", "logseq", id, async () => { await addGraph(id); return 0; });
}
for (const id of ids) {
  await times(1, app => measure("warmup", app, id, async () => { const t = await start(app, id); await sleep(id === "many" ? 15000 : 5000); return t; }));
  await times(QUICK ? 2 : id === "huge" ? 5 : 10, app => measure("start", app, id, async () => { const t = await start(app, id); await sleep(1500); return t; }));
}
for (const id of ids.filter(i => i !== "huge")) await times(QUICK ? 1 : 3, app => measure("idle", app, id, () => idle(app, id)));
await times(QUICK ? 2 : 7, app => measure("second", app, "small", () => second(app)));
for (const id of ids.filter(i => i !== "many")) await times(QUICK ? 1 : 2, app => measure("typing", app, id, () => typing(app, id)));

// ---------------------------------------------------------------- summary
const pick = (test, app, id, f = v => v) => {
  const v = results.filter(r => r.test === test && r.app === app && r.case === id && !r.error).flatMap(r => f(r.value));
  return v.length ? median(v) : null;
};
const rows = [];
const row = (label, f, unit, digits) => {
  const v = APPS.map(f);
  if (v.some(x => x !== null)) rows.push(`| ${label} | ${v.map(x => x === null ? "failed" : x.toFixed(digits) + unit).join(" | ")} |`);
};
for (const id of ids) row(`Start, ${CASES[id].name}`, a => pick("start", a, id, v => v / 1000), " s", 2);
row("Open a second note from outside", a => pick("second", a, "small"), " ms", 0);
for (const id of ids) row(`Private memory (USS), ${CASES[id].name}`, a => pick("idle", a, id, v => v.uss), " MB", 0);
for (const id of ids) row(`Idle CPU (of one core), ${CASES[id].name}`, a => pick("idle", a, id, v => v.idle), " %", 1);
for (const id of ids) row(`Key press → next frame, ${CASES[id].name}`, a => pick("typing", a, id), " ms", 0);
const summary = [`| | ${APPS.join(" | ")} |`, `|---|${APPS.map(() => "---|").join("")}`, ...rows].join("\n") + "\n";
fs.writeFileSync(`${OUT}/summary.md`, summary);
console.log("\n" + summary);
process.exit(0);
