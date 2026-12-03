export type SchemaInput = {
  type?: string;
  title?: string;
  description?: string;
  properties?: Record<string, SchemaInput>;
  required?: string[];
  enum?: unknown[];
  default?: unknown;
  minimum?: number;
  maximum?: number;
  minLength?: number;
  maxLength?: number;
  pattern?: string;
  items?: SchemaInput;
  additionalProperties?: boolean;
};

export type SchemaInputValues = Record<string, string | boolean | undefined>;
export type SchemaFormValueMode = "capability" | "configuration";

export type SchemaValidationIssue =
  | { code: "required"; field: string }
  | { code: "invalid-number"; field: string; kind: "number" | "integer" }
  | { code: "minimum" | "maximum"; field: string; limit: number }
  | { code: "invalid-json"; field: string }
  | { code: "expected-array" | "expected-object"; field: string }
  | { code: "min-length" | "max-length"; field: string; limit: number }
  | { code: "pattern" | "enum"; field: string }
  | { code: "type-mismatch"; field: string; kind: string }
  | { code: "unknown-property"; field: string }
  | { code: "empty-schema" | "invalid-schema" };

export type SchemaValidationResult =
  | { ok: true; value: Record<string, unknown> }
  | { ok: false; issue: SchemaValidationIssue };

type ValueResult =
  { ok: true; value: unknown } | { ok: false; issue: SchemaValidationIssue };

export function validateSchemaInput(
  schema: SchemaInput,
  values: SchemaInputValues,
  mode: SchemaFormValueMode = "capability",
  initialValue?: Record<string, unknown>,
  touched: ReadonlySet<string> = new Set(),
): SchemaValidationResult {
  if (schema.type && schema.type !== "object") {
    return { ok: false, issue: { code: "invalid-schema" } };
  }
  const properties = Object.entries(schema.properties ?? {});
  if (!properties.length && schema.type === "object") {
    return { ok: false, issue: { code: "empty-schema" } };
  }

  const output: Record<string, unknown> =
    mode === "configuration" && initialValue ? { ...initialValue } : {};
  for (const [field, definition] of properties) {
    const value = values[field];
    if (value === undefined) {
      if (schema.required?.includes(field)) {
        return { ok: false, issue: { code: "required", field } };
      }
      if (mode === "configuration" && touched.has(field)) delete output[field];
      continue;
    }
    const keepEmptyString =
      mode === "configuration" &&
      definition.type === "string" &&
      value === "" &&
      (touched.has(field) ||
        (initialValue !== undefined &&
          Object.hasOwn(initialValue, field) &&
          initialValue[field] === ""));
    if (value === "" && !keepEmptyString) {
      if (schema.required?.includes(field)) {
        return { ok: false, issue: { code: "required", field } };
      }
      if (mode === "configuration" && touched.has(field)) delete output[field];
      continue;
    }
    let parsed: unknown = value;
    if (definition.type === "object" || definition.type === "array") {
      try {
        parsed = JSON.parse(String(value));
      } catch {
        return { ok: false, issue: { code: "invalid-json", field } };
      }
    } else if (
      mode === "configuration" &&
      definition.type === "null" &&
      value === "null"
    ) {
      parsed = null;
    }
    const result = validateValue(
      definition,
      parsed,
      field,
      mode === "capability" ||
        (typeof parsed === "string" &&
          definition.type !== "object" &&
          definition.type !== "array"),
    );
    if (!result.ok) return result;
    output[field] = result.value;
  }
  return { ok: true, value: output };
}

function validateValue(
  schema: SchemaInput,
  value: unknown,
  path: string,
  formScalar = false,
): ValueResult {
  if (
    schema.type &&
    ![
      "object",
      "array",
      "boolean",
      "number",
      "integer",
      "string",
      "null",
    ].includes(schema.type)
  ) {
    return { ok: false, issue: { code: "invalid-schema" } };
  }
  let normalized = value;
  if (schema.enum) {
    const canConvertSelectValue =
      formScalar && isJsonScalar(value) && schema.enum.every(isJsonScalar);
    const enumValue = schema.enum.find((option) =>
      canConvertSelectValue
        ? String(option) === String(value)
        : jsonValuesEqual(option, value),
    );
    if (enumValue === undefined)
      return { ok: false, issue: { code: "enum", field: path } };
    normalized = enumValue;
  }

  if (schema.type === "object") {
    if (
      !normalized ||
      typeof normalized !== "object" ||
      Array.isArray(normalized)
    ) {
      return { ok: false, issue: { code: "expected-object", field: path } };
    }
    const source = normalized as Record<string, unknown>;
    const properties = schema.properties ?? {};
    for (const required of schema.required ?? []) {
      if (!Object.hasOwn(source, required)) {
        return {
          ok: false,
          issue: { code: "required", field: `${path}.${required}` },
        };
      }
    }
    if (schema.additionalProperties === false) {
      const extra = Object.keys(source).find((key) => !(key in properties));
      if (extra) {
        return {
          ok: false,
          issue: { code: "unknown-property", field: `${path}.${extra}` },
        };
      }
    }
    const output: Record<string, unknown> = {};
    for (const [key, nestedSchema] of Object.entries(properties)) {
      if (!Object.hasOwn(source, key)) continue;
      const nested = validateValue(nestedSchema, source[key], `${path}.${key}`);
      if (!nested.ok) return nested;
      output[key] = nested.value;
    }
    for (const [key, extraValue] of Object.entries(source)) {
      if (!(key in properties)) output[key] = extraValue;
    }
    return { ok: true, value: output };
  }
  if (schema.type === "array") {
    if (!Array.isArray(normalized)) {
      return { ok: false, issue: { code: "expected-array", field: path } };
    }
    const output: unknown[] = [];
    for (const [index, entry] of normalized.entries()) {
      if (!schema.items) {
        output.push(entry);
        continue;
      }
      const item = validateValue(schema.items, entry, `${path}[${index}]`);
      if (!item.ok) return item;
      output.push(item.value);
    }
    return { ok: true, value: output };
  }
  if (schema.type === "boolean") {
    if (normalized === true || normalized === false)
      return { ok: true, value: normalized };
    if (formScalar && (normalized === "true" || normalized === "false")) {
      return { ok: true, value: normalized === "true" };
    }
    return {
      ok: false,
      issue: { code: "type-mismatch", field: path, kind: "boolean" },
    };
  }
  if (schema.type === "null") {
    return normalized === null
      ? { ok: true, value: null }
      : {
          ok: false,
          issue: { code: "type-mismatch", field: path, kind: "null" },
        };
  }
  if (schema.type === "number" || schema.type === "integer") {
    const numeric = formScalar ? Number(normalized) : normalized;
    if (
      typeof numeric !== "number" ||
      !Number.isFinite(numeric) ||
      (schema.type === "integer" && !Number.isInteger(numeric))
    ) {
      return {
        ok: false,
        issue: { code: "invalid-number", field: path, kind: schema.type },
      };
    }
    if (schema.minimum !== undefined && numeric < schema.minimum) {
      return {
        ok: false,
        issue: { code: "minimum", field: path, limit: schema.minimum },
      };
    }
    if (schema.maximum !== undefined && numeric > schema.maximum) {
      return {
        ok: false,
        issue: { code: "maximum", field: path, limit: schema.maximum },
      };
    }
    return { ok: true, value: numeric };
  }
  if (schema.type === "string" && typeof normalized !== "string") {
    return {
      ok: false,
      issue: { code: "type-mismatch", field: path, kind: "string" },
    };
  }
  if (typeof normalized === "string") {
    if (
      schema.minLength !== undefined &&
      normalized.length < schema.minLength
    ) {
      return {
        ok: false,
        issue: { code: "min-length", field: path, limit: schema.minLength },
      };
    }
    if (
      schema.maxLength !== undefined &&
      normalized.length > schema.maxLength
    ) {
      return {
        ok: false,
        issue: { code: "max-length", field: path, limit: schema.maxLength },
      };
    }
    if (schema.pattern) {
      try {
        if (!new RegExp(schema.pattern).test(normalized))
          return { ok: false, issue: { code: "pattern", field: path } };
      } catch {
        return { ok: false, issue: { code: "invalid-schema" } };
      }
    }
  }
  return { ok: true, value: normalized };
}

function isJsonScalar(value: unknown): boolean {
  return (
    value === null ||
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean"
  );
}

function jsonValuesEqual(left: unknown, right: unknown): boolean {
  if (left === right) return true;
  if (Array.isArray(left) || Array.isArray(right)) {
    return (
      Array.isArray(left) &&
      Array.isArray(right) &&
      left.length === right.length &&
      left.every((value, index) => jsonValuesEqual(value, right[index]))
    );
  }
  if (
    left === null ||
    right === null ||
    typeof left !== "object" ||
    typeof right !== "object"
  )
    return false;
  const leftRecord = left as Record<string, unknown>;
  const rightRecord = right as Record<string, unknown>;
  const leftKeys = Object.keys(leftRecord).sort();
  const rightKeys = Object.keys(rightRecord).sort();
  return (
    leftKeys.length === rightKeys.length &&
    leftKeys.every(
      (key, index) =>
        key === rightKeys[index] &&
        jsonValuesEqual(leftRecord[key], rightRecord[key]),
    )
  );
}
