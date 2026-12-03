import assert from "node:assert/strict";
import test from "node:test";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { DataTable, Field, LogViewer } from "../src/components.tsx";

test("Field connects its label, hint, required state, and validation error to the control", () => {
  const markup = renderToStaticMarkup(
    React.createElement(Field, {
      id: "repository",
      label: "Repository URL",
      hint: "Use an HTTPS GitHub URL",
      error: "Enter a valid URL",
      required: true,
      children: React.createElement("input", { type: "url" }),
    }),
  );
  assert.match(markup, /for="repository"/);
  assert.match(markup, /id="repository"/);
  assert.match(markup, /aria-describedby="repository-hint repository-error"/);
  assert.match(markup, /aria-invalid="true"/);
  assert.match(markup, /aria-required="true"/);
  assert.match(markup, /role="alert"/);
});

test("DataTable renders semantic column headers and a scrollable labeled region", () => {
  const markup = renderToStaticMarkup(
    React.createElement(DataTable, {
      label: "Recent calls",
      columns: [
        { key: "target", header: "Target", render: (row) => row.target },
        {
          key: "duration",
          header: "Duration",
          align: "end",
          render: (row) => row.duration,
        },
      ],
      rows: [{ id: "call-1", target: "image.resize", duration: "42 ms" }],
      rowKey: (row) => row.id,
    }),
  );
  assert.match(markup, /role="region" aria-label="Recent calls"/);
  assert.match(markup, /<th scope="col">Target<\/th>/);
  assert.match(markup, /class="is-end"/);
  assert.match(markup, /image.resize/);
});

test("DataTable gives an explicit empty result without rendering inactive table controls", () => {
  const markup = renderToStaticMarkup(
    React.createElement(DataTable, {
      label: "Recent calls",
      columns: [
        { key: "target", header: "Target", render: (row) => row.target },
      ],
      rows: [],
      rowKey: (row) => row.id,
      emptyMessage: "No calls have been recorded.",
    }),
  );
  assert.match(markup, /role="status"/);
  assert.match(markup, /No calls have been recorded/);
  assert.doesNotMatch(markup, /<table/);
});

test("LogViewer shows explicit bounded-log loss and preserves readable long messages", () => {
  const markup = renderToStaticMarkup(
    React.createElement(LogViewer, {
      label: "Operation logs",
      emptyMessage: "No log entries",
      truncated: true,
      dropped: 3,
      truncatedMessage: "Earlier entries were truncated",
      droppedMessage: (count) => `${count} entries dropped`,
      entries: [
        {
          id: "log-1",
          level: "error",
          message: "invalid input:\nfield is required",
        },
      ],
    }),
  );
  assert.match(markup, /3 entries dropped/);
  assert.match(markup, /<pre>invalid input:/);
  assert.match(markup, /field is required/);
  assert.match(markup, /ui-badge--danger/);
});
