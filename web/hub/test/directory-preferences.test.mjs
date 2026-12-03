import assert from "node:assert/strict";
import test from "node:test";
import {
  applyDirectoryEntries,
  buildDirectoryMigrationPlan,
  catalogPreferencesFromTools,
  DirectoryPreferenceController,
  persistDirectoryMove,
  planDirectoryMove,
} from "../src/data/directory-preferences.ts";
import { TauriHubProvider } from "../src/data/tauri-provider.ts";
import { isDirectoryItems } from "../src/data/desktop-contract.ts";

function tool(id, preference) {
  return {
    id,
    name: { zh: id, en: id },
    description: { zh: "", en: "" },
    category: { zh: "", en: "" },
    version: "1.0.0",
    state: "installed",
    initials: id.slice(0, 2),
    accent: "blue",
    publisher: null,
    updated: "—",
    size: "—",
    capabilities: [],
    dependencies: [],
    preference,
  };
}

function entry(toolId, preference, version = "1.0.0") {
  return { toolId, version, artifactHash: null, preference };
}

function compareDirectoryIdBinary(left, right) {
  return left < right ? -1 : left > right ? 1 : 0;
}

function providerOrder(items) {
  return [...items].sort(
    (left, right) =>
      Number(right.preference.pinned) - Number(left.preference.pinned) ||
      left.preference.order - right.preference.order ||
      compareDirectoryIdBinary(left.id, right.id),
  );
}

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

test("directory items remain authoritative, include hidden tools, and produce explicit legacy preview only", () => {
  const tools = [tool("a"), tool("b")];
  const items = [
    entry("b", { pinned: true, order: 1, visible: false }),
    entry("a", { pinned: false, order: 2, visible: true }),
  ];
  const mapped = applyDirectoryEntries(tools, items);
  assert.deepEqual(
    mapped.map((item) => item.id),
    ["b", "a"],
  );
  assert.deepEqual(catalogPreferencesFromTools(mapped), {
    pinnedIds: ["b"],
    hiddenIds: ["b"],
    orderedIds: ["b", "a"],
  });
  const preview = buildDirectoryMigrationPlan(mapped, {
    pinnedIds: ["a", "missing"],
    hiddenIds: ["b"],
    orderedIds: ["b", "a"],
  });
  assert.deepEqual(preview, [
    { toolId: "b", preference: { pinned: false, visible: false, order: 0 } },
    { toolId: "a", preference: { pinned: true, visible: true, order: 1 } },
  ]);
});

test("a late full-items receipt rereads current directory instead of reverting a newer snapshot", async () => {
  const write = deferred();
  const started = deferred();
  const stamp = { sessionId: "s1", revision: 0 };
  const applied = [];
  let reads = 0;
  const provider = {
    setDirectoryPreferences: () => {
      started.resolve();
      return write.promise;
    },
    getDirectory: async () => {
      reads++;
      return [entry("a", { pinned: true, order: 9, visible: true })];
    },
  };
  const controller = new DirectoryPreferenceController({
    provider,
    getStamp: () => stamp,
    apply: (items) => {
      applied.push(items);
      stamp.revision++;
    },
  });
  const pending = controller.setPreference("a", { pinned: false });
  await started.promise;
  stamp.revision++;
  write.resolve([entry("a", { pinned: false, order: 1, visible: true })]);
  await pending;
  assert.equal(reads, 1);
  assert.equal(applied.length, 1);
  assert.equal(applied[0][0].preference.pinned, true);
});

test("an explicit directory refresh cannot apply a response from an older revision", async () => {
  const read = deferred();
  const started = deferred();
  const stamp = { sessionId: "s1", revision: 0, providerKey: "p1" };
  const oldItems = [entry("a", { pinned: false, order: 0, visible: true })];
  const newItems = [entry("a", { pinned: true, order: 1, visible: true })];
  const applied = [];
  const controller = new DirectoryPreferenceController({
    provider: {
      getDirectory: () => {
        started.resolve();
        return read.promise;
      },
      setDirectoryPreferences: async () => [],
    },
    getStamp: () => stamp,
    apply: (items) => applied.push(items),
  });
  const pending = controller.refresh();
  await started.promise;
  stamp.revision++;
  applied.push(newItems);
  read.resolve(oldItems);
  await pending;
  assert.deepEqual(applied, [newItems]);
});

test("directory refresh fences old session, provider, and superseded request generations", async () => {
  for (const field of ["sessionId", "providerKey"]) {
    const read = deferred();
    const started = deferred();
    const stamp = { sessionId: "s1", revision: 0, providerKey: "p1" };
    let applied = 0;
    const controller = new DirectoryPreferenceController({
      provider: {
        getDirectory: () => {
          started.resolve();
          return read.promise;
        },
        setDirectoryPreferences: async () => [],
      },
      getStamp: () => stamp,
      apply: () => applied++,
    });
    const pending = controller.refresh();
    await started.promise;
    stamp[field] = field === "sessionId" ? "s2" : "p2";
    read.resolve([]);
    await pending;
    assert.equal(applied, 0, field);
  }

  const first = deferred();
  const second = deferred();
  const firstStarted = deferred();
  const secondStarted = deferred();
  const stamp = { sessionId: "s1", revision: 0, providerKey: "p1" };
  const applied = [];
  let reads = 0;
  const controller = new DirectoryPreferenceController({
    provider: {
      getDirectory: () => {
        reads++;
        if (reads === 1) {
          firstStarted.resolve();
          return first.promise;
        }
        secondStarted.resolve();
        return second.promise;
      },
      setDirectoryPreferences: async () => [],
    },
    getStamp: () => stamp,
    apply: (items) => applied.push(items),
  });
  const oldRequest = controller.refresh();
  await firstStarted.promise;
  const currentRequest = controller.refresh();
  first.resolve([entry("a", { pinned: false, order: 0, visible: true })]);
  await oldRequest;
  await secondStarted.promise;
  const latest = [entry("b", { pinned: true, order: 1, visible: true })];
  second.resolve(latest);
  await currentRequest;
  assert.deepEqual(applied, [latest]);
});

test("a fallback query cannot apply a response after a second independent snapshot revision", async () => {
  const write = deferred();
  const read = deferred();
  const writeStarted = deferred();
  const readStarted = deferred();
  const stamp = { sessionId: "s1", revision: 0, providerKey: "p1" };
  const newer = [entry("a", { pinned: true, order: 2, visible: true })];
  const stale = [entry("a", { pinned: false, order: 0, visible: true })];
  const applied = [];
  const controller = new DirectoryPreferenceController({
    provider: {
      setDirectoryPreferences: () => {
        writeStarted.resolve();
        return write.promise;
      },
      getDirectory: () => {
        readStarted.resolve();
        return read.promise;
      },
    },
    getStamp: () => stamp,
    apply: (items) => applied.push(items),
  });
  const pending = controller.setPreference("a", { pinned: false });
  await writeStarted.promise;
  write.reject(new Error("unknown"));
  await readStarted.promise;
  stamp.revision++;
  applied.push(newer);
  read.resolve(stale);
  await assert.rejects(pending, /unknown/);
  assert.deepEqual(applied, [newer]);
});

test("a fallback directory query cannot cross a session or provider change", async () => {
  for (const field of ["sessionId", "providerKey"]) {
    const write = deferred();
    const read = deferred();
    const writeStarted = deferred();
    const readStarted = deferred();
    const stamp = { sessionId: "s1", revision: 0, providerKey: "p1" };
    let applied = 0;
    const controller = new DirectoryPreferenceController({
      provider: {
        setDirectoryPreferences: () => {
          writeStarted.resolve();
          return write.promise;
        },
        getDirectory: () => {
          readStarted.resolve();
          return read.promise;
        },
      },
      getStamp: () => stamp,
      apply: () => applied++,
    });
    const pending = controller.setPreference("a", { pinned: true });
    await writeStarted.promise;
    write.reject(new Error("unknown"));
    await readStarted.promise;
    stamp[field] = field === "sessionId" ? "s2" : "p2";
    read.resolve([]);
    await assert.rejects(pending, /unknown/);
    assert.equal(applied, 0, field);
  }
});

test("an uncertain write queries current directory once and is never automatically replayed", async () => {
  const stamp = { sessionId: "s1", revision: 0 };
  const stored = [entry("a", { pinned: true, order: 0, visible: true })];
  let writes = 0;
  let reads = 0;
  let applied;
  const controller = new DirectoryPreferenceController({
    provider: {
      setDirectoryPreferences: async () => {
        writes++;
        throw new Error("timeout");
      },
      getDirectory: async () => {
        reads++;
        return stored;
      },
    },
    getStamp: () => stamp,
    apply: (items) => {
      applied = items;
      stamp.revision++;
    },
  });
  await assert.rejects(
    controller.setPreference("a", { pinned: true }),
    /timeout/,
  );
  assert.equal(writes, 1);
  assert.equal(reads, 1);
  assert.equal(applied, stored);
});

test("session change fences a late directory receipt", async () => {
  const write = deferred();
  const started = deferred();
  const stamp = { sessionId: "s1", revision: 0 };
  let applied = 0;
  const controller = new DirectoryPreferenceController({
    provider: {
      setDirectoryPreferences: () => {
        started.resolve();
        return write.promise;
      },
      getDirectory: async () => [
        entry("a", { pinned: true, order: 0, visible: true }),
      ],
    },
    getStamp: () => stamp,
    apply: () => applied++,
  });
  const pending = controller.setPreference("a", { pinned: true });
  await started.promise;
  stamp.sessionId = "s2";
  write.resolve([entry("a", { pinned: true, order: 0, visible: true })]);
  await pending;
  assert.equal(applied, 0);
});

test("Tauri directory adapter emits exact read/write requests and accepts immediate receipts", async () => {
  const requests = [];
  const items = [entry("a", { pinned: true, order: 3, visible: false })];
  const provider = new TauriHubProvider({
    invoke: async (_command, args) => {
      requests.push(args.request);
      return requests.length === 1
        ? { kind: "directory", items }
        : { kind: "directory-updated", toolId: "a", items };
    },
    listen: async () => () => undefined,
  });
  assert.deepEqual(await provider.getDirectory(), items);
  assert.deepEqual(
    await provider.setDirectoryPreferences({
      toolId: "a",
      preference: { visible: false },
    }),
    items,
  );
  assert.deepEqual(requests, [
    { type: "directory.get" },
    {
      type: "directory.set-preferences",
      toolId: "a",
      visible: false,
    },
  ]);
});

test("directory receipt parser rejects unknown fields, invalid order, and duplicate tools", () => {
  const valid = [entry("a", { pinned: false, order: 1, visible: true })];
  assert.equal(isDirectoryItems(valid), true);
  assert.equal(isDirectoryItems([{ ...valid[0], extra: "ignored" }]), false);
  assert.equal(
    isDirectoryItems([
      entry("a", { pinned: false, order: 1_000_001, visible: true }),
    ]),
    false,
  );
  assert.equal(isDirectoryItems([...valid, ...valid]), false);
});

test("production move plan changes provider order when default orders are both zero", () => {
  const tools = [
    tool("a", { pinned: false, order: 0, visible: true }),
    tool("b", { pinned: false, order: 0, visible: true }),
  ];
  const plan = planDirectoryMove(tools, "b", -1, ["a", "b"]);
  const orders = new Map(plan.map((item) => [item.toolId, item.order]));
  const reordered = providerOrder(
    tools.map((item) => {
      const order = orders.get(item.id);
      return order === undefined
        ? item
        : { ...item, preference: { ...item.preference, order } };
    }),
  );
  assert.deepEqual(
    reordered.map((item) => item.id),
    ["b", "a"],
  );
});

test("production move preserves native BINARY order for mixed-case dotted IDs", () => {
  const apply = (items, plan) =>
    providerOrder(
      items.map((item) => {
        const patch = plan.find((candidate) => candidate.toolId === item.id);
        return patch
          ? { ...item, preference: { ...item.preference, order: patch.order } }
          : item;
      }),
    );
  const tools = providerOrder([
    tool("com.example.A", { pinned: false, order: 0, visible: true }),
    tool("com.example.a", { pinned: false, order: 0, visible: true }),
    tool("com.example-a", { pinned: false, order: 0, visible: true }),
    tool("com.example.b", { pinned: false, order: 0, visible: true }),
  ]);
  const initial = providerOrder(tools).map((item) => item.id);
  assert.deepEqual(initial, [
    "com.example-a",
    "com.example.A",
    "com.example.a",
    "com.example.b",
  ]);
  const up = planDirectoryMove(tools, "com.example.b", -1, initial);
  const movedUp = apply(tools, up);
  assert.deepEqual(
    movedUp.map((item) => item.id),
    ["com.example-a", "com.example.A", "com.example.b", "com.example.a"],
  );
  assert.deepEqual(
    movedUp
      .map((item) => item.id)
      .filter((id) => id !== "com.example.b"),
    ["com.example-a", "com.example.A", "com.example.a"],
  );
  const down = planDirectoryMove(
    movedUp,
    "com.example.b",
    1,
    movedUp.map((item) => item.id),
  );
  assert.deepEqual(
    apply(movedUp, down).map((item) => item.id),
    initial,
  );
});

test("production move plan normalizes same-order pinned peers and up/down are inverse", () => {
  const tools = [
    tool("p1", { pinned: true, order: 0, visible: true }),
    tool("p2", { pinned: true, order: 0, visible: true }),
    tool("a", { pinned: false, order: 0, visible: true }),
    tool("b", { pinned: false, order: 0, visible: true }),
    tool("c", { pinned: false, order: 0, visible: true }),
    tool("d", { pinned: false, order: 0, visible: true }),
  ];
  const orderedIds = (items) =>
    [...items]
      .sort(
        (left, right) =>
          Number(right.preference.pinned) - Number(left.preference.pinned) ||
          left.preference.order - right.preference.order ||
          compareDirectoryIdBinary(left.id, right.id),
      )
      .map((item) => item.id);
  const apply = (items, plan) =>
    providerOrder(
      items.map((item) => {
        const patch = plan.find((candidate) => candidate.toolId === item.id);
        return patch
          ? { ...item, preference: { ...item.preference, order: patch.order } }
          : item;
      }),
    );
  const first = planDirectoryMove(tools, "c", -1, [
    "p1",
    "p2",
    "a",
    "b",
    "c",
    "d",
  ]);
  const movedUp = apply(tools, first);
  assert.deepEqual(orderedIds(movedUp), ["p1", "p2", "a", "c", "b", "d"]);
  assert.ok(first.every((item) => item.order >= 0 && item.order <= 1_000_000));
  const second = planDirectoryMove(movedUp, "c", 1, orderedIds(movedUp));
  assert.deepEqual(orderedIds(apply(movedUp, second)), orderedIds(tools));
  assert.ok(second.every((item) => item.order >= 0 && item.order <= 1_000_000));
});

test("production move plan renumbers legal maximum order and refuses over-budget directories", () => {
  const tools = [
    tool("a", { pinned: false, order: 1_000_000, visible: true }),
    tool("b", { pinned: false, order: 1_000_000, visible: true }),
  ];
  const plan = planDirectoryMove(tools, "b", -1, ["a", "b"]);
  assert.deepEqual(plan, [
    { toolId: "b", order: 0 },
    { toolId: "a", order: 1 },
  ]);
  const oversized = Array.from({ length: 10_001 }, (_, index) =>
    tool(String(index).padStart(5, "0"), {
      pinned: false,
      order: index,
      visible: true,
    }),
  );
  assert.deepEqual(
    planDirectoryMove(
      oversized,
      "05000",
      1,
      oversized.map((item) => item.id),
    ),
    [],
  );
});

test("production directory move stops at first uncertain write and queries partial state", async () => {
  const stamp = { sessionId: "s1", revision: 0, providerKey: "p1" };
  let stored = [
    entry("a", { pinned: false, order: 0, visible: true }),
    entry("b", { pinned: false, order: 0, visible: true }),
  ];
  let writes = 0;
  let reads = 0;
  const controller = new DirectoryPreferenceController({
    provider: {
      setDirectoryPreferences: async ({ toolId, preference }) => {
        writes++;
        if (writes === 2) throw new Error("timeout");
        stored = stored.map((item) =>
          item.toolId === toolId
            ? { ...item, preference: { ...item.preference, ...preference } }
            : item,
        );
        return stored;
      },
      getDirectory: async () => {
        reads++;
        return stored;
      },
    },
    getStamp: () => stamp,
    apply: (items) => {
      stored = items;
      stamp.revision++;
    },
  });
  const plan = [
    { toolId: "a", order: 1 },
    { toolId: "b", order: 0 },
  ];
  await assert.rejects(persistDirectoryMove(controller, plan), /timeout/);
  assert.equal(writes, 2);
  assert.equal(reads, 1);
  assert.deepEqual(
    stored.map((item) => [item.toolId, item.preference.order]),
    [
      ["a", 1],
      ["b", 0],
    ],
  );
});
