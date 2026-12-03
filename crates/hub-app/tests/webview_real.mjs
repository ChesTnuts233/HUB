/** 隔离真实WebView回归：仅本次桌面子进程启用CDP，不改生产配置或前端源码。 */
import assert from "node:assert/strict";
import { spawn, execFile } from "node:child_process";
import { randomUUID, createHash } from "node:crypto";
import fs from "node:fs";
import net from "node:net";
import path from "node:path";
import process from "node:process";
import console from "node:console";
import { Buffer } from "node:buffer";
import { promisify } from "node:util";
import { URL } from "node:url";

const exec = promisify(execFile);
const root = fs.realpathSync(process.cwd());
const target = fs.realpathSync(path.join(root, "target"));
const fixture = path.join(target, "test-tmp", "personal-webview-" + randomUUID());
const home = path.join(fixture, "home");
const source = path.join(fixture, "source");
const domLifecycle = process.argv[2] === "--dom-lifecycle";
const domInstall = process.argv[2] === "--dom-install" || domLifecycle;
const bin = path.resolve(process.env.CARGO_TARGET_DIR || path.join(target, "c04-target"), "debug");
assert.ok(bin.toLowerCase().startsWith((target + path.sep).toLowerCase()));
assert.equal(process.platform, "win32", "此回归仅为Windows WebView2证据");
fs.mkdirSync(home, { recursive: true });
fs.mkdirSync(source);
fs.copyFileSync(path.join(bin, "examples/desktop_provider.exe"), path.join(source, "provider.exe"));
fs.writeFileSync(path.join(source, "schema.json"), '{"type":"object"}');
const manifest = [
  '[tool]', 'id="com.example.webview"', 'name="WebView real"', 'version="1.0.0"',
  '[runtime]', 'kind="exe"', 'entry="provider.exe"', 'mode="daemon"',
  '[events]', 'publishes=["desktop.cancelled"]',
  '[[provides]]', 'name="run"', 'input="schema.json"', 'output="schema.json"', "",
].join("\n");
fs.writeFileSync(path.join(source, "hub.tool.toml"), manifest);
if (domInstall) {
  const templatePath = fs.realpathSync(process.argv[3]);
  assert.ok(templatePath.toLowerCase().startsWith((target + path.sep).toLowerCase()));
  const template = JSON.parse(fs.readFileSync(templatePath, "utf8"));
  const templateSource = fs.realpathSync(template.source);
  assert.ok(templateSource.toLowerCase().startsWith((target + path.sep).toLowerCase()));
  assert.equal(template.state, "prepared-only-no-app-or-daemon-started");
  fs.cpSync(templateSource, source, { recursive: true });
  assert.equal(createHash("sha256").update(fs.readFileSync(path.join(source, "provider.exe"))).digest("hex"), template.providerSha256);
  // 仅为本轮克隆来源使用既有生命周期工具ID/清单；不改原模板或失败现场。
  fs.writeFileSync(path.join(source, "hub.tool.toml"), manifest);
  if (domLifecycle) fs.writeFileSync(path.join(source, "schema.json"), JSON.stringify({ type: "object", properties: { webview: { type: "boolean", default: true }, mode: { type: "string", enum: ["success", "slow", "error"], default: "success" }, probe: { type: "string", default: "gui234-real-dom" } } }));
  console.log("DOM_SOURCE_CLONED", templateSource, source);
}
console.log("FIXTURE", fixture);
const server = net.createServer();
await new Promise((resolve, reject) => {
  server.once("error", reject);
  server.listen(0, "127.0.0.1", resolve);
});
const port = server.address().port;
await new Promise((resolve) => server.close(resolve));
const env = { ...process.env, HUB_HOME: home };
for (const name of ["HUB_GITHUB_TOKEN", "HUB_SOURCE", "HUB_GITHUB_API_BASE", "HUB_TEST_CREDENTIAL_TOKEN", "HUB_TEST_STAGE", "HUB_TOKEN", "HUB_ENDPOINT", "HUB_TOOL_ID"])
  delete env[name];
env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-address=127.0.0.1 --remote-debugging-port=" + port;
env.WEBVIEW2_USER_DATA_FOLDER = path.join(home, "desktop/webview");
const launchedAt = Date.now();
const app = spawn(path.join(bin, "hub-app.exe"), [], { env, cwd: root, stdio: ["ignore", "pipe", "pipe"] });
let output = "";
const startupTimeline = [];
for (const [name, stream] of [["stdout", app.stdout], ["stderr", app.stderr]]) stream.on("data", (bytes) => {
  fs.appendFileSync(path.join(fixture, "app." + name + ".log"), bytes);
  output = (output + bytes.toString()).slice(-8192);
  if (startupTimeline.length < 256) startupTimeline.push({ at: Date.now(), stream: name, text: bytes.toString().slice(0, 2048) });
});
const exited = new Promise((resolve) => app.once("exit", resolve));
let socket;
let nextId = 0;
const pending = new Map();
const pause = (ms) => new Promise((resolve) => globalThis.setTimeout(resolve, ms));
async function poll(check, milliseconds = 20000) {
  const deadline = Date.now() + milliseconds;
  while (Date.now() < deadline) {
    const result = await check();
    if (result) return result;
    assert.equal(app.exitCode, null, "桌面提前退出：" + output);
    await pause(25);
  }
  throw new Error("observable state handshake timed out");
}
function rpc(method, params) {
  return new Promise((resolve, reject) => {
    const id = ++nextId;
    const timer = globalThis.setTimeout(() => { pending.delete(id); reject(new Error("CDP timeout: " + method)); }, 15000);
    pending.set(id, { resolve, reject, timer });
    socket.send(JSON.stringify({ id, method, params }));
  });
}
async function evaluate(fn, ...args) {
  const expression = "(" + fn.toString() + ")(" + args.map((arg) => JSON.stringify(arg)).join(",") + ")";
  const response = await rpc("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  assert.ok(!response.exceptionDetails, JSON.stringify(response.exceptionDetails));
  return response.result.value;
}
const timeline = [];
let timelineDropped = 0;
let lastSnapshot;
let expectConfirmation = false;
let confirmation;
let coldReadyAt;
function trace(type, data) {
  if (timeline.length < 4096) timeline.push({ at: Date.now(), type, data });
  else timelineDropped++;
}
async function invoke(request) {
  trace("invoke.request", { type: request.type, operationId: request.operationId, invocationId: request.invocationId });
  const result = await evaluate((request) => globalThis.__TAURI_INTERNALS__.invoke("hub_ui_execute", { request }), request);
  trace("invoke.receipt", { kind: result.kind, status: result.status, operationId: result.operationId, invocationId: result.invocationId });
  return result;
}
async function snapshot() {
  const requestedAt = Date.now();
  const result = await evaluate(() => globalThis.__TAURI_INTERNALS__.invoke("hub_ui_snapshot"));
  lastSnapshot = result;
  trace("snapshot", { requestedAt, sessionId: result.sessionId, sequence: result.sequence, status: result.status, reconciling: result.settings?.reconciling, tools: result.tools.map((tool) => ({ id: tool.id, version: tool.version })), operations: result.operations.map((operation) => ({ id: operation.operationId, phase: operation.phase, status: operation.status, error: operation.error?.code })) });
  return result;
}
async function operation(type, fields) {
  const id = randomUUID();
  const result = await invoke({ type, operationId: id, ...fields });
  assert.equal(result.kind, "accepted");
  assert.equal(result.operationId, id);
  assert.equal(result.cancellable, false);
  return terminal(id);
}
async function terminal(id) {
  return poll(async () => {
    const result = (await snapshot()).operations.find((item) => item.operationId === id);
    return result?.finishedAt ? result : null;
  });
}
async function domInstallation() {
  assert.equal((await snapshot()).tools.length, 0, "真实按钮必须从空home开始");
  // 仅观察真实native accepted事件；不制造ID、不改参数、不以invoke替代React表单提交。
  await evaluate(() => {
    const add = [...globalThis.document.querySelectorAll("nav button")].find((button) => button.textContent.trim() === "添加工具");
    if (!add) throw new Error("添加工具导航不存在");
    add.click();
  });
  await poll(async () => evaluate(() => Boolean(globalThis.document.querySelector('input[name="source"][value="local"]'))));
  await evaluate(() => globalThis.document.querySelector('input[name="source"][value="local"]').click());
  await poll(async () => evaluate(() => {
    const input = globalThis.document.querySelector("#local-path");
    if (!input || input.disabled) return false;
    input.focus();
    return true;
  }));
  await rpc("Input.insertText", { text: source });
  await evaluate((expected) => {
    const input = globalThis.document.querySelector("#local-path");
    if (input.value !== expected) throw new Error("实际键盘输入未进入路径字段");
    const button = globalThis.document.querySelector('form button[type="submit"]');
    if (!button || button.disabled || button.textContent.trim() !== "开始安装") throw new Error("开始安装按钮不可用");
    button.click();
    button.click(); // 同一真实按钮同步快速连点，不手造operationId或改变disabled状态。
  }, source);
  const accepted = await poll(async () => evaluate(() => globalThis.__personalEvents.find((item) => item.type === "operation.accepted")));
  console.log("REAL_DOM_INSTALL_NATIVE_ACCEPTED", JSON.stringify(accepted));
  trace("dom.install.accepted", accepted);
  assert.match(accepted.operationId, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i);
  assert.equal(accepted.status, "accepted");
  const completed = await terminal(accepted.operationId);
  assert.equal(completed.status, "completed", JSON.stringify(completed));
  assert.equal(completed.type, "tool.install");
  assert.equal(completed.operationId, accepted.operationId);
  const current = await snapshot();
  assert.ok(current.tools.some((tool) => tool.id === "com.example.webview"));
  // 先验证提交页面的真实终态提示，再导航；切页会按产品逻辑清除页面提示。
  if (domLifecycle) await domNotice("操作已完成", accepted.operationId);
  await evaluate(() => {
    const library = [...globalThis.document.querySelectorAll("nav button")].find((button) => button.textContent.trim() === "工具库");
    if (!library) throw new Error("工具库导航不存在");
    library.click();
  });
  await poll(async () => evaluate(() => globalThis.document.body.innerText.includes("WebView real")));
  assert.equal((await evaluate(() => globalThis.__personalEvents.filter((item) => item.type === "operation.accepted"))).length, 1);
  assert.equal(current.operations.filter((item) => item.type === "tool.install").length, 1);
  console.log("REAL_DOM_DOUBLE_CLICK_SINGLE_OPERATION", "tool.install", accepted.operationId);
  const picture = await rpc("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
  fs.writeFileSync(path.join(fixture, "real-dom-installed.png"), Buffer.from(picture.data, "base64"));
  console.log("PASS real DOM navigation/local path keyboard input/install button -> UI-generated UUID/native accepted/completed -> snapshot tool and rendered library", JSON.stringify({ operation: completed, tools: current.tools.map((tool) => ({ id: tool.id, version: tool.version })), screenshot: path.join(fixture, "real-dom-installed.png") }));
  return completed;
}
async function domButton(text, scope = "", doubleClick = false) {
  await poll(async () => evaluate((text, scope) => [...globalThis.document.querySelectorAll(scope + " button")].some((button) => button.textContent.trim() === text && !button.disabled), text, scope));
  await evaluate((text, scope, doubleClick) => {
    const button = [...globalThis.document.querySelectorAll(scope + " button")].find((button) => button.textContent.trim() === text && !button.disabled);
    if (!button) throw new Error("真实按钮不可用：" + text);
    button.click();
    if (doubleClick) button.click();
  }, text, scope, doubleClick);
}
async function domNavigate(text) { await domButton(text, "nav"); }
async function domNotice(title, id) {
  const notices = await poll(async () => evaluate((title) => {
    const notices = [...globalThis.document.querySelectorAll(".page-notice")].map((node) => node.innerText);
    return notices.some((text) => text.includes(title)) && !notices.some((text) => text.includes("操作处理中")) ? notices : null;
  }, title));
  trace("dom.notice", { id, title, notices });
  console.log("REAL_DOM_TERMINAL_NOTICE", JSON.stringify({ id, title, notices }));
}
async function domAccepted(after, type) {
  const accepted = await poll(async () => evaluate((after) => globalThis.__personalEvents.find((event) => event.type === "operation.accepted" && event.sequence > after), after));
  assert.match(accepted.operationId, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i);
  console.log("REAL_DOM_NATIVE_ACCEPTED", JSON.stringify({ type, ...accepted }));
  trace("dom.accepted", { type, ...accepted });
  return accepted.operationId;
}
async function domTransaction(type, button) {
  const before = (await snapshot()).sequence;
  if (type === "tool.uninstall") expectConfirmation = true;
  await domButton(button, ".detail-hero__actions", type === "tool.upgrade");
  const id = await domAccepted(before, type);
  const result = await terminal(id);
  assert.equal(result.type, type);
  assert.equal(result.status, "completed", JSON.stringify(result));
  const accepted = await evaluate((before) => globalThis.__personalEvents.filter((event) => event.type === "operation.accepted" && event.sequence > before), before);
  assert.equal(accepted.length, 1, "该次真实按钮操作仅允许一个native accepted");
  if (type === "tool.upgrade") console.log("REAL_DOM_DOUBLE_CLICK_SINGLE_OPERATION", type, id);
  await domNotice("操作已完成", id);
  console.log("REAL_DOM_TRANSACTION_COMPLETED", JSON.stringify(result));
  return result;
}
async function domInstalledVersion(expected) {
  const tool = (await snapshot()).tools.find((tool) => tool.id === "com.example.webview");
  assert.equal(tool.version, expected);
  const metadata = await poll(async () => evaluate((expected) => {
    const rows = [...globalThis.document.querySelectorAll(".metadata-card .meta-row")];
    const current = rows.find((row) => row.querySelector("span")?.textContent === "已安装版本");
    return current?.querySelector("strong")?.textContent === expected ? rows.map((row) => row.innerText) : null;
  }, expected));
  console.log("REAL_DOM_INSTALLED_VERSION", expected, JSON.stringify({ tool, metadata }));
}
async function domSubmitCall(mode) {
  await domNavigate("工具详情");
  await domButton("试调能力", ".capability-card");
  await poll(async () => evaluate(() => Boolean(globalThis.document.querySelector("#schema-mode"))));
  await evaluate((mode) => {
    const field = globalThis.document.querySelector("#schema-mode");
    field.value = mode;
    field.dispatchEvent(new globalThis.Event("change", { bubbles: true }));
  }, mode);
  const before = (await snapshot()).sequence;
  await domButton("调用能力", "form.schema-form");
  return domAccepted(before, "tool.invoke");
}
async function domPersonalLifecycle() {
  await domButton("查看详情", ".tool-card");
  await domInstalledVersion("1.0.0");
  fs.writeFileSync(path.join(source, "hub.tool.toml"), manifest.replace('version="1.0.0"', 'version="1.1.0"'));
  await domNavigate("运行监控");
  await domButton("刷新状态");
  await domNavigate("工具详情");
  const beforeUpgrade = (await snapshot()).tools.find((tool) => tool.id === "com.example.webview");
  assert.equal(beforeUpgrade.latestVersion, null);
  assert.equal(beforeUpgrade.canUpgrade, true);
  assert.equal(beforeUpgrade.state, "installed");
  const upgraded = await domTransaction("tool.upgrade", "从来源升级");
  assert.equal(upgraded.output.version, "1.1.0");
  await domInstalledVersion("1.1.0");
  const history = (await snapshot()).tools.find((tool) => tool.id === "com.example.webview").installedVersions;
  assert.deepEqual(history.filter((version) => !version.current).map((version) => version.version), ["1.0.0"]);
  const renderedHistory = await poll(async () => evaluate(() => {
    const text = globalThis.document.querySelector(".installed-version-list")?.innerText;
    return text?.includes("1.0.0") && text.includes("1.1.0（当前）") ? text : null;
  }));
  console.log("REAL_DOM_ROLLBACK_HISTORY", JSON.stringify({ history, renderedHistory, selection: "唯一非current版本1.0.0；现有回滚按钮回退到上一版本，没有任意版本选择器" }));
  await domTransaction("tool.rollback", "回滚版本");
  await domInstalledVersion("1.0.0");
  for (const mode of ["success", "slow", "error"]) {
    const id = await domSubmitCall(mode);
    if (mode === "slow") {
      await poll(async () => evaluate((id) => globalThis.__personalEvents.some((event) => event.invocationId === id && event.type === "operation.log"), id));
      await domNavigate("运行监控");
      await evaluate((id) => {
        const card = [...globalThis.document.querySelectorAll(".operation-activity")].find((card) => card.innerText.includes(id));
        const cancel = [...(card?.querySelectorAll("button") ?? [])].find((button) => button.textContent.trim() === "取消调用" && !button.disabled);
        if (!cancel) throw new Error("对应调用的取消按钮不可用");
        cancel.click();
      }, id);
    }
    const result = await terminal(id);
    assert.equal(result.status, mode === "success" ? "completed" : mode === "slow" ? "cancelled" : "failed", JSON.stringify(result));
    if (mode === "error") assert.equal(result.error.code, "invalid_input");
    await domNotice(mode === "success" ? "操作已完成" : mode === "slow" ? "调用已取消" : "操作失败", id);
    await domNavigate("运行监控");
    const events = (await evaluate(() => globalThis.__personalEvents)).filter((event) => event.invocationId === id);
    const progress = events.filter((event) => event.type === "operation.progress").map((event) => [event.progress, event.message]);
    assert.deepEqual(progress, mode === "success" ? [[0.25, "started"], [1, "finished"]] : [[0.25, "started"]]);
    assert.equal(events.filter((event) => event.type === "operation.log").length, 1);
    const terminalEvent = events.find((event) => ["operation.completed", "operation.cancelled", "operation.failed"].includes(event.type));
    assert.ok(events.filter((event) => ["operation.progress", "operation.log"].includes(event.type)).every((event) => event.sequence < terminalEvent.sequence));
    if (mode === "success") {
      assert.equal(result.output.echo.webview, true);
      await poll(async () => evaluate((id) => {
        const card = [...globalThis.document.querySelectorAll(".operation-activity")].find((card) => card.innerText.includes(id));
        return card?.innerText.includes("finished") && card.innerText.includes("100%") && !card.innerText.includes("started");
      }, id));
    }
    console.log("PASS_REAL_DOM_CALL", JSON.stringify({ mode, id, progress, result, events }));
  }
  await domNavigate("工具详情");
  await domTransaction("tool.uninstall", "卸载工具");
  assert.equal(confirmation.type, "confirm");
  assert.equal(confirmation.message, "确认卸载这个工具吗？");
  assert.equal((await snapshot()).tools.length, 0);
  await domNavigate("工具库");
  await poll(async () => evaluate(() => !globalThis.document.body.innerText.includes("WebView real")));
  const notices = await evaluate(() => globalThis.__personalNoticeTimeline);
  console.log("REAL_DOM_NOTICE_TIMELINE", JSON.stringify(notices));
  console.log("PASS real DOM install/upgrade-from-source/previous-version rollback/invoke/cancel/error/confirmed uninstall; GUI3 terminal notices; GUI4 ordered source progress and terminal monitor");
}
try {
  const page = await poll(async () => {
    try {
      const pages = await (await globalThis.fetch("http://127.0.0.1:" + port + "/json/list", { signal: globalThis.AbortSignal.timeout(1000) })).json();
      return pages.find((page) => /^https?:\/\/tauri\.localhost/.test(page.url));
    } catch { return null; }
  });
  socket = new globalThis.WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => { socket.addEventListener("open", resolve, { once: true }); socket.addEventListener("error", reject, { once: true }); });
  socket.addEventListener("message", (message) => {
    const response = JSON.parse(String(message.data));
    if (response.method === "Page.javascriptDialogOpening" && expectConfirmation && response.params.type === "confirm") {
      expectConfirmation = false;
      confirmation = response.params;
      trace("dom.confirm", confirmation);
      rpc("Page.handleJavaScriptDialog", { accept: true }).catch((error) => trace("dom.confirm.error", String(error)));
      return;
    }
    const waiter = pending.get(response.id);
    if (!waiter) return;
    pending.delete(response.id);
    globalThis.clearTimeout(waiter.timer);
    if (response.error) waiter.reject(new Error(JSON.stringify(response.error)));
    else waiter.resolve(response.result);
  });
  await poll(async () => evaluate(() => Boolean(globalThis.__TAURI_INTERNALS__?.invoke)));
  // invoke桥先于React首帧可用；等待实际DOM挂载，仍不调用native或刷新页面。
  await poll(async () => evaluate(() => globalThis.document.body.innerText.length > 30), Math.max(1, launchedAt + 25000 - Date.now()));
  const dom = await evaluate(() => ({ observedAt: Date.now(), timeOrigin: globalThis.performance.timeOrigin, navigation: globalThis.performance.getEntriesByType("navigation").map((entry) => ({ domContentLoadedEventEnd: entry.domContentLoadedEventEnd, loadEventEnd: entry.loadEventEnd })), title: globalThis.document.title, text: globalThis.document.body.innerText.slice(0, 3000), scripts: [...globalThis.document.scripts].map((script) => script.src), styles: [...globalThis.document.querySelectorAll('link[rel="stylesheet"]')].map((link) => link.href) }));
  assert.ok(dom.text.length > 30, "当前bundle必须实际渲染");
  console.log("RENDERED", JSON.stringify(dom));
  trace("initial.dom", dom);
  // 从正在运行的WebView取实际资源字节，不用exe时间戳或仅磁盘dist代替嵌入证明。
  await rpc("Page.enable", {});
  const tree = await rpc("Page.getResourceTree", {});
  const dist = path.join(root, "web/hub/dist");
  const assets = [...fs.readFileSync(path.join(dist, "index.html"), "utf8").matchAll(/(?:src|href)="\.\/(assets\/[^"?]+\.(?:js|css))"/g)].map((match) => match[1]);
  assert.equal(assets.length, 2, "必须核对当前index的JS与CSS");
  for (const name of assets) {
    const url = [...dom.scripts, ...dom.styles].find((url) => new URL(url).pathname === "/" + name);
    assert.ok(url, "当前bundle资源未实际加载：" + name);
    const content = await rpc("Page.getResourceContent", { frameId: tree.frameTree.frame.id, url });
    const bytes = Buffer.from(content.content, content.base64Encoded ? "base64" : "utf8");
    const actual = createHash("sha256").update(bytes).digest("hex");
    const expected = createHash("sha256").update(fs.readFileSync(path.join(dist, name))).digest("hex");
    assert.equal(actual, expected, "WebView加载内容必须等于当前冻结dist");
    console.log("LOADED_ASSET_SHA256", url, actual);
    trace("loaded.asset", { url, sha256: actual });
  }
  // 先订阅再提交，真实走Tauri事件插件和主窗口ACL。
  await evaluate(async () => {
    globalThis.__personalEvents = [];
    globalThis.__personalEventTimeline = [];
    globalThis.__personalEventsDropped = 0;
    globalThis.__personalNoticeTimeline = [];
    const observeNotice = () => {
      const text = [...globalThis.document.querySelectorAll(".page-notice")].map((node) => node.innerText).join("\n");
      const history = globalThis.__personalNoticeTimeline;
      if (history.length < 200 && text !== history.at(-1)?.text) history.push({ at: Date.now(), text, eventSequence: globalThis.__personalEvents.at(-1)?.sequence ?? 0 });
    };
    new globalThis.MutationObserver(observeNotice).observe(globalThis.document.body, { subtree: true, childList: true, characterData: true });
    observeNotice();
    const handler = globalThis.__TAURI_INTERNALS__.transformCallback((event) => {
      globalThis.__personalEvents.push(event.payload);
      const payload = event.payload;
      globalThis.__personalEventTimeline.push({ at: Date.now(), type: payload.type, sessionId: payload.sessionId, sequence: payload.sequence, operationId: payload.operationId, invocationId: payload.invocationId, phase: payload.phase, status: payload.status });
      if (globalThis.__personalEvents.length > 600) {
        globalThis.__personalEvents.shift();
        globalThis.__personalEventTimeline.shift();
        globalThis.__personalEventsDropped++;
      }
    });
    return globalThis.__TAURI_INTERNALS__.invoke("plugin:event|listen", { event: "hub-ui-event", target: { kind: "Any" }, handler });
  });
  if (domLifecycle) {
    // 首次健康断言前不读native/status、不刷新、不额外制造事件；只读DOM。
    const coldDeadline = launchedAt + 25000;
    await poll(async () => evaluate(() => {
      const badge = globalThis.document.querySelector(".topbar-actions .ui-badge")?.textContent.trim();
      const adapter = globalThis.document.querySelector(".preview-banner")?.innerText;
      return badge === "桌面服务" && adapter?.includes("adapter: desktop") && !globalThis.document.body.innerText.includes("HUB 本地服务离线");
    }), Math.max(1, coldDeadline - Date.now()));
    await domNavigate("添加工具");
    await poll(async () => evaluate(() => Boolean(globalThis.document.querySelector('input[name="source"][value="local"]'))));
    await evaluate(() => globalThis.document.querySelector('input[name="source"][value="local"]').click());
    await poll(async () => evaluate(() => {
      const input = globalThis.document.querySelector("#local-path");
      const submit = globalThis.document.querySelector('form button[type="submit"]');
      return input && !input.matches(":disabled") && submit && !submit.matches(":disabled");
    }), Math.max(1, coldDeadline - Date.now()));
    coldReadyAt = Date.now();
    console.log("PASS_COLD_START_UI_READY_WITHOUT_NATIVE_READ_OR_REFRESH", JSON.stringify({ launchedAt, readyAt: coldReadyAt, elapsedMs: coldReadyAt - launchedAt, startupTimeline, frontendFirstSnapshotTimingCaptured: false, frontendSubscribeTimingCaptured: false }));
  }
  // 仅在UI独立健康之后确认真实home/连接和本轮Child归属。
  const initial = await snapshot();
  assert.equal(initial.status, "connected");
  assert.equal(path.resolve(initial.settings.storagePath), path.resolve(home));
  assert.ok(initial.settings.capabilities.includes("call.cancel"));
  assert.deepEqual(initial.settings.installSources, ["local", "github"]);
  const endpoint = JSON.parse(fs.readFileSync(path.join(home, "run/endpoint.json"), "utf8"));
  const owner = await exec("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", "(Get-CimInstance Win32_Process -Filter 'ProcessId=" + endpoint.process_id + "').ParentProcessId"], { timeout: 10000 });
  assert.equal(Number(owner.stdout.trim()), app.pid);
  console.log("REAL_WEBVIEW", page.url, "APP_PID", app.pid, "OWNED_DAEMON_PID", endpoint.process_id, "HOME", home);
  const installed = domInstall
    ? await domInstallation()
    : await operation("tool.install", { source: { kind: "local", path: source } });
  assert.equal(installed.status, "completed", JSON.stringify(installed));
  assert.equal(installed.output.restartRequired, false);
  const installedTool = (await snapshot()).tools.find((tool) => tool.id === "com.example.webview");
  assert.equal(installedTool.publisher, null);
  assert.equal(installedTool.latestVersion, null);
  assert.equal(installedTool.restartRequired, false);
  try {
    await poll(async () => evaluate(() => globalThis.document.body.innerText.includes("WebView real")));
  } catch (error) {
    console.log("RECONCILIATION_FAILURE", JSON.stringify(await evaluate(() => ({ text: globalThis.document.body.innerText, events: globalThis.__personalEvents }))));
    console.log("NATIVE_SNAPSHOT_AFTER_INSTALL", JSON.stringify(await snapshot()));
    throw error;
  }
  const picture = await rpc("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
  fs.writeFileSync(path.join(fixture, "current-installed.png"), Buffer.from(picture.data, "base64"));
  console.log("CURRENT_FRONTEND_RECONCILED", path.join(fixture, "current-installed.png"));
  if (domLifecycle) {
    await domPersonalLifecycle();
  } else {
  const id = randomUUID();
  assert.equal((await invoke({ type: "tool.invoke", invocationId: id, capability: "com.example.webview.run", input: { webview: true } })).operationId, id);
  const success = await terminal(id);
  assert.equal(success.status, "completed", JSON.stringify(success));
  assert.equal(success.output.echo.webview, true);
  const logs = await invoke({ type: "call.logs", invocationId: id });
  assert.equal(logs.entries.length, 1);
  const events = await evaluate(() => globalThis.__personalEvents);
  const own = events.filter((event) => event.invocationId === id);
  assert.equal(own.filter((event) => event.type === "operation.progress").length, 2);
  assert.equal(own.filter((event) => event.type === "operation.log").length, 1);
  assert.deepEqual(own.filter((event) => event.type === "operation.progress").map((event) => [event.progress, event.message]), [[0.25, "started"], [1, "finished"]]);
  assert.ok(own.some((event) => event.type === "operation.completed"));
  for (let index = 1; index < events.length; index++) assert.ok(events[index].sequence > events[index - 1].sequence);
  const slow = randomUUID();
  await invoke({ type: "tool.invoke", invocationId: slow, capability: "com.example.webview.run", input: { mode: "slow" } });
  await poll(async () => (await invoke({ type: "call.logs", invocationId: slow })).entries.length === 1);
  assert.equal((await invoke({ type: "call.cancel", invocationId: slow })).kind, "cancel-requested");
  assert.equal((await terminal(slow)).status, "cancelled");
  const failure = randomUUID();
  await invoke({ type: "tool.invoke", invocationId: failure, capability: "com.example.webview.run", input: { mode: "error" } });
  assert.equal((await terminal(failure)).error.code, "invalid_input");
  fs.writeFileSync(path.join(source, "hub.tool.toml"), manifest.replace('version="1.0.0"', 'version="1.1.0"'));
  const upgraded = await operation("tool.upgrade", { toolId: "com.example.webview" });
  assert.equal(upgraded.status, "completed");
  assert.equal(upgraded.output.restartRequired, false);
  assert.equal((await snapshot()).tools.find((tool) => tool.id === "com.example.webview").version, "1.1.0");
  const rollback = await operation("tool.rollback", { toolId: "com.example.webview" });
  assert.equal(rollback.status, "completed");
  assert.equal(rollback.output.restartRequired, false);
  const rolled = (await snapshot()).tools.find((tool) => tool.id === "com.example.webview");
  assert.equal(rolled.version, "1.0.0");
  assert.equal(rolled.source.kind, "local");
  assert.equal(rolled.installedVersions.length, 2);
  assert.equal((await operation("tool.uninstall", { toolId: "com.example.webview" })).status, "completed");
  assert.equal((await snapshot()).tools.length, 0);
  await poll(async () => evaluate(() => !globalThis.document.body.innerText.includes("WebView real")));
  console.log("PASS real current-bundle WebView render / typed IPC / accepted UUID / event ACL / 2 progress + 1 log / cancel terminal / error / local install-upgrade-rollback-uninstall / version-source snapshot");
  }
} catch (error) {
  // 全局失败也覆盖publisher断言之前的旧空快照；不再额外调用native改变现场。
  const browser = socket?.readyState === 1
    ? await evaluate(() => ({ text: globalThis.document.body.innerText, scripts: [...globalThis.document.scripts].map((script) => script.src), styles: [...globalThis.document.querySelectorAll('link[rel="stylesheet"]')].map((link) => link.href), events: globalThis.__personalEventTimeline ?? [], eventsDropped: globalThis.__personalEventsDropped ?? 0, notices: globalThis.__personalNoticeTimeline ?? [], buttons: [...globalThis.document.querySelectorAll("button")].map((button) => ({ text: button.textContent, disabled: button.disabled })) })).catch((diagnosticError) => ({ diagnosticError: String(diagnosticError) }))
    : null;
  const failedAt = Date.now();
  const afterFailureSnapshot = domLifecycle && !coldReadyAt && socket?.readyState === 1
    ? await snapshot().catch((failure) => ({ error: String(failure) }))
    : undefined;
  const diagnostic = { error: String(error), launchedAt, failedAt, coldReadyAt, startupTimeline, timeline, timelineDropped, lastSnapshot, browser, afterFailureSnapshot };
  const diagnosticPath = path.join(fixture, "failure-diagnostics.json");
  fs.writeFileSync(diagnosticPath, JSON.stringify(diagnostic, null, 2));
  console.log("FAILURE_DIAGNOSTICS", diagnosticPath, JSON.stringify(diagnostic));
  throw error;
} finally {
  socket?.close();
  for (const waiter of pending.values()) globalThis.clearTimeout(waiter.timer);
  // home唯一且由本测试创建；只停止本app启动的daemon，再仅回收所持桌面Child树。
  try {
    if (fs.existsSync(path.join(home, "run/endpoint.json"))) {
      const endpoint = JSON.parse(fs.readFileSync(path.join(home, "run/endpoint.json"), "utf8"));
      const owner = await exec("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", "(Get-CimInstance Win32_Process -Filter 'ProcessId=" + endpoint.process_id + "').ParentProcessId"], { timeout: 10000 });
      assert.equal(Number(owner.stdout.trim()), app.pid, "拒绝停止不属于本轮app的daemon");
      await exec(path.join(bin, "hub.exe"), ["stop", "--json"], { env, cwd: root, timeout: 20000 });
    }
  } finally {
    if (app.exitCode === null) await exec("taskkill.exe", ["/PID", String(app.pid), "/T", "/F"], { timeout: 15000 });
    await Promise.race([exited, pause(10000).then(() => { throw new Error("owned app failed to exit"); })]);
    console.log("OWNED_APP_REAPED", app.pid, "测试回收不代表托盘正常退出验收", output.slice(-1500));
  }
}
