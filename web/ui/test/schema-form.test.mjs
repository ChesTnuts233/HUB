import assert from "node:assert/strict";
import test from "node:test";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { SchemaForm, schemaFormInitialValues } from "../src/SchemaForm.tsx";
import { validateSchemaInput } from "../src/schema-validation.ts";

const schema = {
  type: "object",
  additionalProperties: false,
  required: ["name", "count", "mode", "items", "config"],
  properties: {
    name: { type: "string", minLength: 2, maxLength: 8, pattern: "^[A-Z]+$" },
    count: { type: "integer", minimum: 1, maximum: 3 },
    mode: { type: "string", enum: ["success", "slow"] },
    items: { type: "array", items: { type: "string" } },
    config: {
      type: "object",
      required: ["enabled"],
      properties: { enabled: { type: "boolean" } },
      additionalProperties: false,
    },
  },
};

test("SchemaForm exposes required fields and lets users enter invalid numeric values for local validation", () => {
  const markup = renderToStaticMarkup(
    React.createElement(SchemaForm, {
      schema,
      submitLabel: "Run capability",
      formatIssue: () => "Input is invalid",
      onSubmit: () => {},
    }),
  );
  assert.match(markup, /aria-required="true"/);
  assert.match(markup, /inputMode="decimal"/);
  assert.doesNotMatch(markup, /<input[^>]+type="number"/);
  assert.match(markup, /<select/);
  assert.match(markup, /<textarea/);
});

test("SchemaForm renders compound defaults as valid JSON ready to submit", () => {
  const markup = renderToStaticMarkup(
    React.createElement(SchemaForm, {
      schema: {
        type: "object",
        properties: {
          config: { type: "object", default: { enabled: true } },
          items: { type: "array", default: ["a"] },
        },
      },
      submitLabel: "Run",
      formatIssue: () => "Invalid input",
      onSubmit: () => {},
    }),
  );
  assert.match(markup, /\{&quot;enabled&quot;:true\}/);
  assert.match(markup, /\[&quot;a&quot;\]/);
  assert.doesNotMatch(markup, /\[object Object\]/);
});

test("capability input still uses declared defaults and boolean controls", () => {
  const capabilitySchema = {
    type: "object",
    properties: {
      enabled: { type: "boolean", default: true },
      config: { type: "object", default: { mode: "safe" } },
    },
  };
  const values = schemaFormInitialValues(capabilitySchema);
  assert.deepEqual(values, {
    enabled: true,
    config: '{"mode":"safe"}',
  });
  const markup = renderToStaticMarkup(
    React.createElement(SchemaForm, {
      schema: capabilitySchema,
      submitLabel: "Run",
      formatIssue: () => "Invalid input",
      onSubmit: () => {},
    }),
  );
  assert.match(markup, /type="checkbox" checked=""/);
  assert.match(markup, /mode.*safe/);
});

test("SchemaForm hydrates explicit saved values without inserting schema defaults", () => {
  const saved = {
    name: "SAVED",
    count: 2,
    mode: "slow",
    items: ["existing", "value"],
    config: { enabled: false },
  };
  const markup = renderToStaticMarkup(
    React.createElement(SchemaForm, {
      schema: {
        ...schema,
        properties: {
          ...schema.properties,
          name: { ...schema.properties.name, default: "not-saved" },
        },
      },
      initialValue: saved,
      submitLabel: "Save",
      formatIssue: () => "Invalid input",
      onSubmit: () => {},
    }),
  );
  assert.match(markup, /value="SAVED"/);
  assert.match(markup, /value="2"/);
  assert.match(markup, /value="slow"/);
  assert.match(markup, /[&quot;existing&quot;,&quot;value&quot;]/);
  assert.match(markup, /{&quot;enabled&quot;:false}/);
  assert.doesNotMatch(markup, /value="not-saved"/);

  const result = validateSchemaInput(schema, {
    name: saved.name,
    count: String(saved.count),
    mode: saved.mode,
    items: JSON.stringify(saved.items),
    config: JSON.stringify(saved.config),
  });
  assert.deepEqual(result, { ok: true, value: saved });
  const partial = renderToStaticMarkup(
    React.createElement(SchemaForm, {
      schema: {
        type: "object",
        properties: { name: { type: "string", default: "do-not-insert" } },
      },
      initialValue: {},
      submitLabel: "Save",
      formatIssue: () => "Invalid input",
      onSubmit: () => {},
    }),
  );
  assert.match(partial, /value=""/);
  assert.doesNotMatch(partial, /do-not-insert/);
});

test("configuration forms preserve absent booleans, empty strings, zero, null, and nested values", () => {
  const configurationSchema = {
    type: "object",
    properties: {
      label: { type: "string" },
      enabled: { type: "boolean", default: true },
      count: { type: "integer" },
      nullable: { type: "null" },
      active: { type: "boolean" },
      config: {
        type: "object",
        properties: {
          label: { type: "string" },
          active: { type: "boolean" },
        },
      },
      rows: { type: "array", items: { type: "null" } },
    },
  };
  const saved = {
    label: "",
    count: 0,
    nullable: null,
    active: false,
    config: { label: "", active: false },
    rows: [null, null],
  };
  const fields = schemaFormInitialValues(configurationSchema, saved);
  assert.deepEqual(fields, {
    label: "",
    enabled: undefined,
    count: "0",
    nullable: "null",
    active: "false",
    config: JSON.stringify(saved.config),
    rows: JSON.stringify(saved.rows),
  });
  assert.deepEqual(
    validateSchemaInput(configurationSchema, fields, "configuration", saved),
    { ok: true, value: saved },
  );
  assert.deepEqual(
    validateSchemaInput(
      configurationSchema,
      { ...fields, label: "changed", active: undefined },
      "configuration",
      saved,
      new Set(["label", "active"]),
    ),
    {
      ok: true,
      value: {
        label: "changed",
        count: 0,
        nullable: null,
        config: saved.config,
        rows: saved.rows,
      },
    },
  );
  const markup = renderToStaticMarkup(
    React.createElement(SchemaForm, {
      schema: configurationSchema,
      initialValue: saved,
      unsetLabel: "Unset",
      trueLabel: "True",
      falseLabel: "False",
      submitLabel: "Save",
      formatIssue: () => "Invalid input",
      onSubmit: () => {},
    }),
  );
  assert.match(markup, /value="" selected="">Unset/);
  assert.match(markup, /value="false" selected="">False/);
  assert.match(markup, /value="0"/);
  assert.match(markup, /value="null"/);
});

test("configuration mode still reports a missing required property", () => {
  const requiredSchema = {
    type: "object",
    required: ["label"],
    properties: { label: { type: "string" } },
  };
  const initial = {};
  const fields = schemaFormInitialValues(requiredSchema, initial);
  assert.deepEqual(fields, { label: undefined });
  assert.deepEqual(
    validateSchemaInput(requiredSchema, fields, "configuration", initial),
    { ok: false, issue: { code: "required", field: "label" } },
  );
});

test("configuration SchemaForm does not display compound schema defaults when saved keys are absent", () => {
  const configSchema = {
    type: "object",
    properties: {
      options: { type: "object", default: { enabled: true } },
      entries: { type: "array", default: ["sample"] },
      nullable: { type: "null", default: null },
    },
  };
  const initialValue = {};
  const markup = renderToStaticMarkup(
    React.createElement(SchemaForm, {
      schema: configSchema,
      initialValue,
      valueMode: "configuration",
      submitLabel: "Save",
      formatIssue: () => "Invalid input",
      onSubmit: () => {},
    }),
  );
  assert.match(markup, /<textarea[^>]*placeholder="\{\}"[^>]*><\/textarea>/);
  assert.match(markup, /<textarea[^>]*placeholder="\[\]"[^>]*><\/textarea>/);
  assert.doesNotMatch(markup, /\{&quot;enabled&quot;:true\}|sample/);
  const values = schemaFormInitialValues(
    configSchema,
    initialValue,
    "configuration",
  );
  assert.deepEqual(values, {
    options: undefined,
    entries: undefined,
    nullable: undefined,
  });
  assert.deepEqual(
    validateSchemaInput(configSchema, values, "configuration", initialValue),
    { ok: true, value: {} },
  );

  const saved = {
    options: { enabled: false },
    entries: ["saved"],
    nullable: null,
  };
  const savedMarkup = renderToStaticMarkup(
    React.createElement(SchemaForm, {
      schema: configSchema,
      initialValue: saved,
      valueMode: "configuration",
      submitLabel: "Save",
      formatIssue: () => "Invalid input",
      onSubmit: () => {},
    }),
  );
  assert.match(savedMarkup, /&quot;enabled&quot;:false/);
  assert.match(savedMarkup, /saved/);
  assert.match(savedMarkup, /value="null"/);
  assert.deepEqual(
    validateSchemaInput(
      configSchema,
      schemaFormInitialValues(configSchema, saved, "configuration"),
      "configuration",
      saved,
    ),
    { ok: true, value: saved },
  );
});

test("Schema validation reports missing required input before any operation can be prepared", () => {
  const result = validateSchemaInput(schema, {
    name: "",
    count: "2",
    mode: "success",
    items: '["a"]',
    config: '{"enabled":true}',
  });
  assert.deepEqual(result, {
    ok: false,
    issue: { code: "required", field: "name" },
  });
});

test("Schema validation rejects numeric boundaries, fractional integers, and pattern violations", () => {
  const base = {
    name: "RUN",
    mode: "success",
    items: "[]",
    config: '{"enabled":false}',
  };
  assert.deepEqual(validateSchemaInput(schema, { ...base, count: "0" }), {
    ok: false,
    issue: { code: "minimum", field: "count", limit: 1 },
  });
  assert.deepEqual(validateSchemaInput(schema, { ...base, count: "4" }), {
    ok: false,
    issue: { code: "maximum", field: "count", limit: 3 },
  });
  assert.deepEqual(validateSchemaInput(schema, { ...base, count: "1.5" }), {
    ok: false,
    issue: { code: "invalid-number", field: "count", kind: "integer" },
  });
  assert.deepEqual(
    validateSchemaInput(schema, { ...base, name: "Run", count: "2" }),
    {
      ok: false,
      issue: { code: "pattern", field: "name" },
    },
  );
});

test("Schema validation enforces enums, JSON shape, nested requirements, and allowed properties", () => {
  const base = { name: "RUN", count: "2", mode: "success" };
  assert.deepEqual(
    validateSchemaInput(schema, {
      ...base,
      mode: "unknown",
      items: "[]",
      config: '{"enabled":true}',
    }),
    {
      ok: false,
      issue: { code: "enum", field: "mode" },
    },
  );
  assert.deepEqual(
    validateSchemaInput(schema, {
      ...base,
      items: "{ }",
      config: '{"enabled":true}',
    }),
    {
      ok: false,
      issue: { code: "expected-array", field: "items" },
    },
  );
  assert.deepEqual(
    validateSchemaInput(schema, {
      ...base,
      items: "[1]",
      config: '{"enabled":true}',
    }),
    {
      ok: false,
      issue: { code: "type-mismatch", field: "items[0]", kind: "string" },
    },
  );
  assert.deepEqual(
    validateSchemaInput(schema, { ...base, items: "[]", config: "{}" }),
    {
      ok: false,
      issue: { code: "required", field: "config.enabled" },
    },
  );
  assert.deepEqual(
    validateSchemaInput(schema, {
      ...base,
      items: "[]",
      config: '{"enabled":true,"extra":1}',
    }),
    {
      ok: false,
      issue: { code: "unknown-property", field: "config.extra" },
    },
  );
});

test("Schema validation converts a complete valid form to the native JSON input shape", () => {
  const result = validateSchemaInput(schema, {
    name: "RUN",
    count: "2",
    mode: "success",
    items: '["probe"]',
    config: '{"enabled":true}',
  });
  assert.deepEqual(result, {
    ok: true,
    value: {
      name: "RUN",
      count: 2,
      mode: "success",
      items: ["probe"],
      config: { enabled: true },
    },
  });
});

test("JSON nested enum validation keeps strict number/string and compound JSON types", () => {
  const nestedInteger = {
    type: "object",
    properties: {
      items: { type: "array", items: { type: "integer", enum: [1] } },
    },
  };
  assert.deepEqual(validateSchemaInput(nestedInteger, { items: '["1"]' }), {
    ok: false,
    issue: { code: "enum", field: "items[0]" },
  });
  assert.deepEqual(validateSchemaInput(nestedInteger, { items: "[1]" }), {
    ok: true,
    value: { items: [1] },
  });

  assert.deepEqual(
    validateSchemaInput(
      {
        type: "object",
        properties: { count: { type: "integer", enum: [1, 2] } },
      },
      { count: "2" },
    ),
    { ok: true, value: { count: 2 } },
  );

  const compoundEnum = {
    type: "object",
    properties: {
      config: {
        type: "object",
        enum: [{ enabled: true }],
        properties: { enabled: { type: "boolean" } },
      },
    },
  };
  assert.deepEqual(
    validateSchemaInput(compoundEnum, { config: '{"other":true}' }),
    {
      ok: false,
      issue: { code: "enum", field: "config" },
    },
  );
  assert.deepEqual(
    validateSchemaInput(compoundEnum, { config: '{"enabled":true}' }),
    {
      ok: true,
      value: { config: { enabled: true } },
    },
  );
  const arrayEnum = {
    type: "object",
    properties: { items: { type: "array", enum: [["a"]] } },
  };
  assert.deepEqual(validateSchemaInput(arrayEnum, { items: '["b"]' }), {
    ok: false,
    issue: { code: "enum", field: "items" },
  });
  assert.deepEqual(validateSchemaInput(arrayEnum, { items: '["a"]' }), {
    ok: true,
    value: { items: ["a"] },
  });
});
