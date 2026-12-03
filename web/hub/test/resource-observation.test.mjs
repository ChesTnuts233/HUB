import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { mapDesktopSnapshot } from "../src/data/desktop-contract.ts";
import { ToolResourcePanel } from "../src/ToolResourcePanel.tsx";
import { translate } from "../src/i18n.ts";

const resource = (overrides = {}) => ({
  state: "available",
  reason: null,
  ownerVersion: "1.2.0",
  runtimeId: "b40d09c2-2e21-4cdd-b24e-2131a19842d1",
  processId: 9132,
  spawnObservedAtMs: 1_800_000_000_000,
  osStartedAtMs: null,
  sampledAtMs: 1_800_000_001_000,
  cpuTimeMs: 0,
  cpuPercent: 0,
  cpuScope: "owned-process-tree",
  memoryBytes: null,
  peakWorkingSetBytes: null,
  memoryScope: null,
  memoryState: "unknown",
  memoryReason: "safe-memory-query-unavailable",
  ...overrides,
});

const snapshot = (sample, monitoringOverrides = {}) =>
  mapDesktopSnapshot({
    status: "connected",
    sessionId: "resource-session",
    sequence: 3,
    connectedTools: ["org.example.runtime"],
    tools: [
      {
        id: "org.example.runtime",
        name: "Runtime Tool",
        description: "Example",
        category: "Tools",
        version: "1.2.0",
        latestVersion: null,
        state: "installed",
        publisher: null,
        source: { kind: "local", location: null, revision: null },
        canUpgrade: false,
        installedVersions: [],
        capabilities: [],
        dependencies: [],
        resources: sample,
      },
    ],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    settings: {
      status: "connected",
      resourceMonitoring: {
        supported: true,
        minimumIntervalMs: 1000,
        maxSamples: 128,
        cpuSource: "windows-job",
        memorySupported: false,
        osStartTimeSupported: false,
        truncated: false,
        cpuNormalization: "single-core",
        ...monitoringOverrides,
      },
      capabilities: [],
      installSources: [],
    },
  });

test("snapshot resource mapping preserves real zero, null, identity and distinct observation times", () => {
  const mapped = snapshot(resource());
  assert.deepEqual(mapped.tools[0].resources, resource());
  assert.equal(mapped.tools[0].resources.cpuPercent, 0);
  assert.equal(mapped.tools[0].resources.cpuTimeMs, 0);
  assert.equal(mapped.tools[0].resources.memoryBytes, null);
  assert.equal(mapped.tools[0].resources.osStartedAtMs, null);
  assert.equal(mapped.tools[0].resources.spawnObservedAtMs, 1_800_000_000_000);
  assert.equal(mapped.tools[0].resources.sampledAtMs, 1_800_000_001_000);
  assert.equal(mapped.settings.resourceMonitoring.minimumIntervalMs, 1000);
});

test("production detail resource panel shows zero separately from unknown and never substitutes spawn time for OS time", () => {
  const mapped = snapshot(resource());
  const html = renderToStaticMarkup(
    createElement(ToolResourcePanel, {
      tool: mapped.tools[0],
      monitoring: mapped.settings.resourceMonitoring,
      reconciling: true,
      language: "en",
      t: (key) => translate("en", key),
      canRefresh: true,
      refreshing: false,
      onRefresh: () => {},
    }),
  );
  assert.match(html, />0%<\/code>/);
  assert.match(html, />0 ms<\/code>/);
  assert.match(html, /Operating system start time/);
  assert.match(html, /Not provided/);
  assert.match(html, /The service is reconciling state/);
  assert.match(html, /Windows Job process tree/);
  const spawnTime = new Date(1_800_000_000_000).toLocaleString("en-US", {
    hour12: false,
  });
  const sampleTime = new Date(1_800_000_001_000).toLocaleString("en-US", {
    hour12: false,
  });
  assert.ok(spawnTime !== sampleTime);
  assert.ok(html.includes(spawnTime));
  assert.ok(html.includes(sampleTime));
});

test("resource panel labels memory state and memory reason distinctly in both locales", () => {
  const mapped = snapshot(
    resource({
      memoryBytes: null,
      peakWorkingSetBytes: null,
      memoryScope: null,
      memoryState: "unknown",
      memoryReason: "process-exited",
    }),
  );
  for (const [language, labels] of [
    ["zh", ["内存状态", "内存原因"]],
    ["en", ["Memory status", "Memory reason"]],
  ]) {
    const html = renderToStaticMarkup(
      createElement(ToolResourcePanel, {
        tool: mapped.tools[0],
        monitoring: mapped.settings.resourceMonitoring,
        reconciling: false,
        language,
        t: (key) => translate(language, key),
        canRefresh: false,
        refreshing: false,
        onRefresh: () => {},
      }),
    );
    assert.ok(html.includes(labels[0]));
    assert.ok(html.includes(labels[1]));
  }
});

test("production resource panel preserves CPU values above 100 percent and displays unknown metrics as unknown", () => {
  const mapped = snapshot(
    resource({
      state: "unknown",
      reason: "runtime-version-mismatch",
      ownerVersion: null,
      runtimeId: null,
      processId: null,
      spawnObservedAtMs: null,
      sampledAtMs: null,
      cpuTimeMs: null,
      cpuPercent: 225.5,
      cpuScope: null,
    }),
  );
  const html = renderToStaticMarkup(
    createElement(ToolResourcePanel, {
      tool: mapped.tools[0],
      monitoring: mapped.settings.resourceMonitoring,
      reconciling: false,
      language: "en",
      t: (key) => translate("en", key),
      canRefresh: false,
      refreshing: false,
      onRefresh: () => {},
    }),
  );
  assert.match(html, />225.5%<\/code>/);
  assert.match(html, /Not reported/);
  assert.match(html, /The running version differs from the installed version/);
  assert.match(html, /disabled/);
});

test("independent working-set state preserves real zero and peak when CPU is warming", () => {
  const mapped = snapshot(
    resource({
      state: "warming-up",
      reason: "cpu-needs-two-samples",
      cpuPercent: null,
      memoryBytes: 0,
      peakWorkingSetBytes: 4096,
      memoryScope: "owned-process",
      memoryState: "available",
      memoryReason: null,
    }),
    {
      memorySupported: true,
      memoryKind: "working-set",
      memoryPeakField: "peakWorkingSetBytes",
      memoryScope: "owned-process",
    },
  );
  const sample = mapped.tools[0].resources;
  assert.equal(sample.memoryState, "available");
  assert.equal(sample.memoryBytes, 0);
  assert.equal(sample.peakWorkingSetBytes, 4096);
  assert.equal(sample.memoryScope, "owned-process");
  assert.equal(mapped.settings.resourceMonitoring.memoryKind, "working-set");
  const html = renderToStaticMarkup(
    createElement(ToolResourcePanel, {
      tool: mapped.tools[0],
      monitoring: mapped.settings.resourceMonitoring,
      reconciling: false,
      language: "en",
      t: (key) => translate("en", key),
      canRefresh: false,
      refreshing: false,
      onRefresh: () => {},
    }),
  );
  assert.match(html, /Current working set/);
  assert.match(html, />0 B<\/code>/);
  assert.match(html, /Peak working set/);
  assert.match(html, />4,096 B<\/code>/);
  assert.match(html, /Managed tool process/);
  assert.match(html, /not its process tree or exclusive physical memory/i);
  assert.match(html, /Not reported/);
});

test("CPU availability does not override unknown memory and older daemon memory maps conservatively", () => {
  const unavailable = resource({
    memoryBytes: null,
    peakWorkingSetBytes: null,
    memoryScope: null,
    memoryState: "unknown",
    memoryReason: "process-exited",
  });
  const mapped = snapshot(unavailable);
  assert.equal(mapped.tools[0].resources.state, "available");
  assert.equal(mapped.tools[0].resources.memoryState, "unknown");
  assert.equal(mapped.tools[0].resources.memoryReason, "process-exited");
  const legacy = resource();
  delete legacy.memoryState;
  delete legacy.peakWorkingSetBytes;
  delete legacy.memoryScope;
  const legacyMapped = snapshot(legacy);
  assert.equal(legacyMapped.tools[0].resources.memoryState, undefined);
  assert.equal(legacyMapped.tools[0].resources.memoryBytes, null);
});

test("resource mapping rejects out-of-contract reasons and non-single-core metadata", () => {
  assert.throws(() => snapshot(resource({ reason: "D:\\private path" })));
  assert.throws(() =>
    snapshot(resource({ memoryState: "available", memoryBytes: null })),
  );
  assert.throws(() =>
    snapshot(resource({ memoryState: "unknown", peakWorkingSetBytes: 1 })),
  );
  assert.throws(() =>
    snapshot(
      resource({ memoryState: "unknown", memoryReason: "raw OS error" }),
    ),
  );
  const wire = {
    status: "connected",
    sessionId: "resource-session",
    sequence: 1,
    connectedTools: [],
    tools: [],
    calls: [],
    activeCalls: [],
    operations: [],
    plugins: [],
    settings: {
      status: "connected",
      resourceMonitoring: {
        supported: true,
        minimumIntervalMs: 1000,
        maxSamples: 128,
        cpuSource: "windows-job",
        memorySupported: false,
        osStartTimeSupported: false,
        truncated: false,
        cpuNormalization: "per-core",
      },
      capabilities: [],
      installSources: [],
    },
  };
  assert.throws(() => mapDesktopSnapshot(wire));
});
