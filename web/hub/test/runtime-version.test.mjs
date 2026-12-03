import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { URL } from "node:url";
import { mapDesktopSnapshot } from "../src/data/desktop-contract.ts";
import { selectCurrentRuntimeVersion } from "../src/data/runtime-version.ts";

const nativeSnapshot = mapDesktopSnapshot(
  JSON.parse(
    readFileSync(
      new URL(
        "./fixtures/plan08-native-snapshots/snapshot-connected-observed.json",
        import.meta.url,
      ),
      "utf8",
    ),
  ),
);
const provider = { source: "desktop" };
const selectedTool = nativeSnapshot.tools[0];
const selection = (overrides = {}) => ({
  snapshot: nativeSnapshot,
  currentSnapshot: nativeSnapshot,
  provider,
  currentProvider: provider,
  providerMode: "desktop",
  selectedToolId: selectedTool.id,
  tool: selectedTool,
  ...overrides,
});

test("running version comes from the current native resource observation", () => {
  assert.equal(selectCurrentRuntimeVersion(selection()), "1.0.0");
});

test("runtime version rejects stale provider, snapshot, tool and stopped or unknown observations", () => {
  assert.equal(
    selectCurrentRuntimeVersion(
      selection({ currentSnapshot: { ...nativeSnapshot } }),
    ),
    null,
  );
  assert.equal(
    selectCurrentRuntimeVersion(
      selection({ currentProvider: { source: "desktop" } }),
    ),
    null,
  );
  assert.equal(
    selectCurrentRuntimeVersion(selection({ tool: { ...selectedTool } })),
    null,
  );
  assert.equal(
    selectCurrentRuntimeVersion(
      selection({ selectedToolId: "com.example.other" }),
    ),
    null,
  );
  assert.equal(
    selectCurrentRuntimeVersion(selection({ providerMode: "demo" })),
    null,
  );
  assert.equal(
    selectCurrentRuntimeVersion(
      selection({
        snapshot: { ...nativeSnapshot, connectedToolIds: [] },
        currentSnapshot: { ...nativeSnapshot, connectedToolIds: [] },
      }),
    ),
    null,
  );

  for (const resource of [
    { ...selectedTool.resources, state: "unknown" },
    { ...selectedTool.resources, ownerVersion: null },
    { ...selectedTool.resources, runtimeId: null },
    { ...selectedTool.resources, processId: null },
    { ...selectedTool.resources, sampledAtMs: null },
    { ...selectedTool.resources, reason: "runtime-version-mismatch" },
    { ...selectedTool.resources, reason: "process-exited" },
  ]) {
    const tool = { ...selectedTool, resources: resource };
    const snapshot = { ...nativeSnapshot, tools: [tool] };
    assert.equal(
      selectCurrentRuntimeVersion(
        selection({ snapshot, currentSnapshot: snapshot, tool }),
      ),
      null,
    );
  }
});
