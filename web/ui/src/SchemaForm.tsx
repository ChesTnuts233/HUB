import { useState, type FormEvent } from "react";
import { Button, Notice } from "@hub/ui";
import {
  validateSchemaInput,
  type SchemaInput,
  type SchemaInputValues,
  type SchemaFormValueMode,
  type SchemaValidationIssue,
} from "./schema-validation.js";

export function SchemaForm({
  schema,
  submitLabel,
  formatIssue,
  initialValue,
  valueMode = initialValue === undefined ? "capability" : "configuration",
  unsetLabel = "Unset",
  trueLabel = "True",
  falseLabel = "False",
  onDirty,
  disabled = false,
  onSubmit,
}: {
  schema: unknown;
  submitLabel: string;
  formatIssue: (issue: SchemaValidationIssue) => string;
  initialValue?: Record<string, unknown>;
  valueMode?: SchemaFormValueMode;
  unsetLabel?: string;
  trueLabel?: string;
  falseLabel?: string;
  onDirty?: () => void;
  disabled?: boolean;
  onSubmit: (value: Record<string, unknown>) => void;
}) {
  const root = asSchema(schema);
  const entries = Object.entries(root.properties ?? {});
  const [values, setValues] = useState<SchemaInputValues>(() =>
    schemaFormInitialValues(root, initialValue, valueMode),
  );
  const [touched, setTouched] = useState<Set<string>>(() => new Set());
  const [issue, setIssue] = useState<SchemaValidationIssue | null>(null);
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (disabled) return;
    const result = validateSchemaInput(
      root,
      values,
      valueMode,
      initialValue,
      touched,
    );
    if (!result.ok) {
      setIssue(result.issue);
      return;
    }
    setIssue(null);
    onSubmit(result.value);
  };
  const issueId = issue
    ? `schema-error-${
        "field" in issue ? issue.field.replace(/[^a-zA-Z0-9_-]/g, "-") : "form"
      }`
    : undefined;
  const updateValue = (key: string, value: string | boolean) => {
    setValues((current) => ({ ...current, [key]: value }));
    setTouched((current) => new Set(current).add(key));
    onDirty?.();
  };
  const updateUnset = (key: string) => {
    setValues((current) => ({ ...current, [key]: undefined }));
    setTouched((current) => new Set(current).add(key));
    onDirty?.();
  };

  return (
    <form className="schema-form" onSubmit={submit} noValidate>
      {root.description ? <p>{root.description}</p> : null}
      {entries.map(([key, field]) => {
        const id = `schema-${key.replace(/[^a-zA-Z0-9_-]/g, "-")}`;
        const label = field.title ?? key;
        const required = root.required?.includes(key) ?? false;
        const fieldIssue =
          issue &&
          "field" in issue &&
          (issue.field === key ||
            issue.field.startsWith(`${key}.`) ||
            issue.field.startsWith(`${key}[`));
        const controlProps = {
          "aria-required": required || undefined,
          "aria-invalid": fieldIssue || undefined,
          "aria-describedby": fieldIssue ? issueId : undefined,
          disabled,
        };
        if (field.type === "boolean" && valueMode === "configuration") {
          return (
            <label className="schema-field" key={key} htmlFor={id}>
              <span>
                {label}
                {required ? " *" : ""}
              </span>
              <select
                id={id}
                className="field__control"
                value={values[key] === undefined ? "" : String(values[key])}
                {...controlProps}
                onChange={(event) =>
                  event.target.value === ""
                    ? updateUnset(key)
                    : updateValue(key, event.target.value === "true")
                }
              >
                <option value="">{unsetLabel}</option>
                <option value="true">{trueLabel}</option>
                <option value="false">{falseLabel}</option>
              </select>
            </label>
          );
        }
        if (field.type === "boolean") {
          return (
            <label
              className="schema-field schema-field--check"
              key={key}
              htmlFor={id}
            >
              <span>
                {label}
                {required ? " *" : ""}
              </span>
              <input
                id={id}
                type="checkbox"
                checked={values[key] === true}
                {...controlProps}
                onChange={(event) => updateValue(key, event.target.checked)}
              />
            </label>
          );
        }
        return (
          <label className="schema-field" key={key} htmlFor={id}>
            <span>
              {label}
              {required ? " *" : ""}
            </span>
            {field.enum && field.type !== "object" && field.type !== "array" ? (
              <select
                id={id}
                className="field__control"
                value={schemaFormDisplayValue(values[key], field, valueMode)}
                {...controlProps}
                onChange={(event) => updateValue(key, event.target.value)}
              >
                <option value="">—</option>
                {field.enum.map((option) => (
                  <option key={String(option)} value={String(option)}>
                    {String(option)}
                  </option>
                ))}
              </select>
            ) : field.type === "object" || field.type === "array" ? (
              <textarea
                id={id}
                className="field__control"
                value={schemaFormDisplayValue(values[key], field, valueMode)}
                placeholder={field.type === "array" ? "[]" : "{}"}
                {...controlProps}
                onChange={(event) => updateValue(key, event.target.value)}
              />
            ) : (
              <input
                id={id}
                className="field__control"
                type="text"
                inputMode={
                  field.type === "number" || field.type === "integer"
                    ? "decimal"
                    : undefined
                }
                value={schemaFormDisplayValue(values[key], field, valueMode)}
                {...controlProps}
                onChange={(event) => updateValue(key, event.target.value)}
              />
            )}
            {field.description ? <small>{field.description}</small> : null}
          </label>
        );
      })}
      {issue ? (
        <Notice tone="danger">
          <span id={issueId} role="alert">
            {formatIssue(issue)}
          </span>
        </Notice>
      ) : null}
      <Button type="submit" variant="primary" disabled={disabled}>
        {submitLabel}
      </Button>
    </form>
  );
}

function schemaFormDisplayValue(
  value: string | boolean | undefined,
  field: SchemaInput,
  mode: SchemaFormValueMode,
): string {
  if (value !== undefined) return String(value);
  if (mode === "configuration" || field.default === undefined) return "";
  if (field.type === "object" || field.type === "array")
    return JSON.stringify(field.default) ?? "";
  return String(field.default);
}

export function schemaFormInitialValues(
  schema: SchemaInput,
  initialValue?: Record<string, unknown>,
  mode: SchemaFormValueMode = initialValue === undefined
    ? "capability"
    : "configuration",
): SchemaInputValues {
  return Object.fromEntries(
    Object.entries(schema.properties ?? {}).map(([key, field]) => {
      if (mode === "configuration") {
        if (!initialValue || !Object.hasOwn(initialValue, key))
          return [key, undefined];
        const saved = initialValue[key];
        if (field.type === "boolean") return [key, String(saved)];
        if (field.type === "object" || field.type === "array")
          return [key, JSON.stringify(saved) ?? ""];
        if (field.type === "null" && saved === null) return [key, "null"];
        return [key, String(saved)];
      }
      if (field.type === "boolean") return [key, field.default === true];
      if (field.default === undefined) return [key, ""];
      if (field.type === "object" || field.type === "array")
        return [key, JSON.stringify(field.default) ?? ""];
      return [key, String(field.default)];
    }),
  );
}

function asSchema(value: unknown): SchemaInput {
  return value && typeof value === "object" ? (value as SchemaInput) : {};
}
