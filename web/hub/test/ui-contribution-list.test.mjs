import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { UiContributionList } from "../src/UiContributionList.ts";

test("panel titles render as text and the isolation-pending entry stays disabled", () => {
  const title = "<img src=x onerror=alert(1)>";
  const markup = renderToStaticMarkup(
    createElement(UiContributionList, {
      owner: { kind: "tool", id: "org.tool" },
      descriptors: [
        {
          owner: { kind: "tool", id: "org.tool" },
          ownerVersion: "1.2.0",
          contributionId: "settings-panel",
          kind: "panel",
          placement: "panel",
          eligibleToolIds: [],
          title,
          mountable: false,
          disabledReason: "isolation-pending",
        },
      ],
      customUi: { enabled: false, contributionsError: null },
      language: "en",
    }),
  );
  assert.ok(markup.includes("&lt;img src=x onerror=alert(1)&gt;"));
  assert.equal(markup.includes("<img src=x"), false);
  assert.match(markup, /disabled/);
  assert.equal(markup.includes("<iframe"), false);
  assert.match(markup, /Desktop isolation checks are incomplete/);
});

test("three stage 16 placements stay owner/target scoped and disabled pending isolation", () => {
  const descriptors = [
    {
      owner: { kind: "plugin", id: "org.plugin" },
      ownerVersion: "1",
      contributionId: "menu",
      kind: "menu",
      placement: "main-menu",
      eligibleToolIds: [],
      title: "Extensions",
      mountable: false,
      disabledReason: "isolation-pending",
    },
    {
      owner: { kind: "plugin", id: "org.plugin" },
      ownerVersion: "1",
      contributionId: "action",
      kind: "tool_action",
      placement: "tool-context",
      eligibleToolIds: ["org.tool"],
      title: "Inspect",
      mountable: false,
      disabledReason: "isolation-pending",
    },
  ];
  const props = {
    descriptors,
    customUi: { enabled: false, contributionsError: null },
    language: "en",
  };
  const menu = renderToStaticMarkup(
    createElement(UiContributionList, { ...props, placement: "main-menu" }),
  );
  assert.match(menu, /Extensions/);
  assert.match(menu, /disabled/);
  assert.equal(menu.includes("Inspect"), false);
  const action = renderToStaticMarkup(
    createElement(UiContributionList, {
      ...props,
      placement: "tool-context",
      toolId: "org.tool",
      toolVersion: "2.1.0",
    }),
  );
  assert.match(action, /Inspect/);
  assert.match(action, /org.tool · 2.1.0/);
  assert.equal(action.includes("Extensions"), false);
  assert.equal(
    renderToStaticMarkup(
      createElement(UiContributionList, {
        ...props,
        placement: "tool-context",
        toolId: "org.other",
        toolVersion: "1.0.0",
      }),
    ),
    "",
  );
  assert.equal(
    renderToStaticMarkup(
      createElement(UiContributionList, {
        ...props,
        placement: "tool-context",
        toolId: "org.tool",
      }),
    ),
    "",
  );
});

test("empty descriptor arrays do not create a panel or an implied absence claim", () => {
  const markup = renderToStaticMarkup(
    createElement(UiContributionList, {
      owner: { kind: "plugin", id: "org.plugin" },
      descriptors: [],
      customUi: { enabled: false, contributionsError: null },
      language: "zh",
    }),
  );
  assert.equal(markup, "");
});
