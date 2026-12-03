import assert from "node:assert/strict";
import test from "node:test";
import {
  PluginSettingsEditorGuard,
  pluginSettingsSelectionDecision,
  readPluginSettingsForEditor,
} from "../src/data/plugin-settings-editor.ts";
import {
  emptyPluginSettingsPanelState,
  requestPluginSettingsSelection,
  resolvePluginSettingsPanelView,
  settlePluginSettingsDiscard,
  updatePluginSettingsPanelDirty,
} from "../src/data/plugin-settings-panel-state.ts";

const identity = (overrides = {}) => ({
  provider: { source: "desktop" },
  sessionId: "session-a",
  pluginId: "org.example.plugin",
  pluginVersion: "1.0.0",
  contributionId: "org.example.plugin.preferences",
  contributionPresent: true,
  ...overrides,
});

const response = (overrides = {}) => ({
  kind: "plugin-settings",
  pluginId: "org.example.plugin",
  contributionId: "org.example.plugin.preferences",
  ownerVersion: "1.0.0",
  revision: 1,
  savedVersion: "1.0.0",
  schema: { type: "object", properties: { label: { type: "string" } } },
  value: { label: "saved" },
  valid: true,
  schemaMatches: true,
  restartRequired: false,
  applyState: "stopped",
  ...overrides,
});

test("late reads from replaced owner/provider/session/contribution cannot publish", () => {
  for (const nextIdentity of [
    identity({ pluginVersion: "2.0.0" }),
    identity({ provider: { source: "desktop" } }),
    identity({ sessionId: "session-b" }),
    identity({ contributionId: "org.example.plugin.other" }),
  ]) {
    const guard = new PluginSettingsEditorGuard();
    const oldIdentity = identity();
    guard.updateIdentity(oldIdentity);
    const pendingRead = guard.beginRead();
    guard.updateIdentity(nextIdentity);
    assert.equal(guard.applyRead(pendingRead, response()), false);
    assert.equal(guard.loadedOwnerVersion, undefined);
    assert.equal(guard.isIdentityCurrent(), false);
  }
});

test("deferred production read is fenced by the live owner and session before publishing", async () => {
  const guard = new PluginSettingsEditorGuard();
  const original = identity();
  guard.updateIdentity(original);
  const token = guard.beginRead();
  let resolveRead;
  const pendingRead = readPluginSettingsForEditor(
    guard,
    token,
    () =>
      new Promise((resolve) => {
        resolveRead = resolve;
      }),
  );
  guard.updateIdentity(identity({ pluginVersion: "2.0.0" }));
  resolveRead(response());
  assert.deepEqual(await pendingRead, { status: "stale" });
  assert.equal(guard.loadedOwnerVersion, undefined);
  assert.equal(guard.isIdentityCurrent(), false);
});

test("unmount invalidates a late read and terminal callback", () => {
  const guard = new PluginSettingsEditorGuard();
  guard.updateIdentity(identity());
  const pendingRead = guard.beginRead();
  const pendingSave = guard.beginSave();
  guard.invalidate();
  assert.equal(guard.applyRead(pendingRead, response()), false);
  assert.equal(guard.canAutoVerify(pendingSave), false);
});

test("read begun before a draft edit preserves the draft when its response arrives", () => {
  const guard = new PluginSettingsEditorGuard();
  guard.updateIdentity(identity());
  const firstRead = guard.beginRead();
  assert.equal(guard.applyRead(firstRead, response()), true);
  const pendingRead = guard.beginRead();
  guard.markEdited();
  assert.equal(guard.applyRead(pendingRead, response({ revision: 2 })), false);
  assert.equal(guard.isDirty(), true);
  assert.equal(guard.loadedRevision, 1);
});

test("deferred read does not replace a draft edited while the read is pending", async () => {
  const guard = new PluginSettingsEditorGuard();
  guard.updateIdentity(identity());
  const first = guard.beginRead();
  assert.equal(guard.applyRead(first, response()), true);
  const token = guard.beginRead();
  let resolveRead;
  const pendingRead = readPluginSettingsForEditor(
    guard,
    token,
    () =>
      new Promise((resolve) => {
        resolveRead = resolve;
      }),
  );
  guard.markEdited();
  resolveRead(response({ revision: 2, value: { label: "new server" } }));
  assert.deepEqual(await pendingRead, { status: "stale" });
  assert.equal(guard.loadedRevision, 1);
  assert.equal(guard.isDirty(), true);
});

test("save completion cannot trigger a reread over edits made after submission", () => {
  const guard = new PluginSettingsEditorGuard();
  guard.updateIdentity(identity());
  const firstRead = guard.beginRead();
  assert.equal(guard.applyRead(firstRead, response()), true);
  guard.markEdited();
  const submitted = guard.beginSave();
  assert.ok(submitted);
  assert.equal(guard.canAutoVerify(submitted), true);
  guard.markEdited();
  assert.equal(guard.canAutoVerify(submitted), false);
  assert.equal(guard.isDirty(), true);
});

test("closing or changing contribution asks before discarding dirty form state", () => {
  assert.equal(pluginSettingsSelectionDecision(true, false), "confirm");
  assert.equal(pluginSettingsSelectionDecision(true, true), "apply");
  assert.equal(pluginSettingsSelectionDecision(false, false), "apply");
});

test("production panel state retains the only dirty editor through empty and unknown descriptors", () => {
  const listed = [
    { id: "org.example.plugin.preferences", title: "Preferences" },
  ];
  for (const descriptors of [[], undefined]) {
    let panel = emptyPluginSettingsPanelState();
    panel = requestPluginSettingsSelection(panel, listed[0].id, listed);
    panel = updatePluginSettingsPanelDirty(panel, listed[0].id, true);
    const view = resolvePluginSettingsPanelView(panel, descriptors);
    assert.equal(view.contribution?.id, listed[0].id);
    assert.equal(view.contributionPresent, false);
    assert.equal(view.descriptorsUnknown, descriptors === undefined);

    panel = requestPluginSettingsSelection(panel, null, descriptors);
    assert.equal(panel.openId, listed[0].id);
    assert.equal(panel.pendingSelection, null);
    panel = settlePluginSettingsDiscard(panel, false, descriptors);
    assert.equal(panel.openId, listed[0].id);
    assert.equal(panel.dirtyContributionId, listed[0].id);
    assert.equal(
      resolvePluginSettingsPanelView(panel, descriptors).contribution?.id,
      listed[0].id,
    );

    panel = requestPluginSettingsSelection(panel, null, descriptors);
    panel = settlePluginSettingsDiscard(panel, true, descriptors);
    assert.equal(panel.openId, null);
    assert.equal(panel.dirtyContributionId, null);
    assert.equal(
      resolvePluginSettingsPanelView(panel, descriptors).contribution,
      undefined,
    );
  }
});

test("removed sole contribution fences an in-flight settings response before the retained editor can publish", async () => {
  const guard = new PluginSettingsEditorGuard();
  guard.updateIdentity(identity());
  const token = guard.beginRead();
  let resolveRead;
  const pendingRead = readPluginSettingsForEditor(
    guard,
    token,
    () =>
      new Promise((resolve) => {
        resolveRead = resolve;
      }),
  );
  guard.updateIdentity(identity({ contributionPresent: false }));
  resolveRead(response());
  assert.deepEqual(await pendingRead, { status: "stale" });
  assert.equal(guard.isIdentityCurrent(), false);
  assert.equal(guard.loadedRevision, undefined);
});
