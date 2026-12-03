"""从 hub-protocol 的 JSON Schema 生成两种 SDK 类型；只依赖标准库。"""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SCHEMAS = ROOT / "crates/hub-protocol/schemas"


def typename(schema, language):
    if schema is True or not schema:
        return "JsonValue" if language == "ts" else "Any"
    if schema is False:
        return "never" if language == "ts" else "Any"
    if "$ref" in schema:
        name = schema["$ref"].rsplit("/", 1)[-1]
        return name if language == "ts" else repr(name)
    for key in ("anyOf", "oneOf", "allOf"):
        if key in schema:
            items = list(dict.fromkeys(typename(item, language) for item in schema[key]))
            if len(items) == 1:
                return items[0]
            if language == "ts":
                return "(" + (" & " if key == "allOf" else " | ").join(items) + ")"
            return "Union[" + ", ".join(items) + "]"
    kind = schema.get("type")
    if isinstance(kind, list):
        return typename({"anyOf": [{"type": item} for item in kind]}, language)
    if "enum" in schema and language == "ts":
        return " | ".join(json.dumps(item) for item in schema["enum"])
    primitives = {
        "null": ("null", "None"),
        "string": ("string", "str"),
        "integer": ("number", "int"),
        "number": ("number", "float"),
        "boolean": ("boolean", "bool"),
    }
    if kind in primitives:
        return primitives[kind][0 if language == "ts" else 1]
    if kind == "array":
        item = typename(schema.get("items", {}), language)
        return "Array<" + item + ">" if language == "ts" else "List[" + item + "]"
    if kind == "object":
        if language == "ts":
            props = schema.get("properties", {})
            if props:
                required = schema.get("required", [])
                return (
                    "{ "
                    + "; ".join(
                        json.dumps(key)
                        + ("" if key in required else "?")
                        + ": "
                        + typename(value, language)
                        for key, value in sorted(props.items())
                    )
                    + " }"
                )
            item = schema.get("additionalProperties", {})
            return "Record<string, " + typename(item, language) + ">"
        return "Dict[str, Any]"
    return "JsonValue" if language == "ts" else "Any"


def generate():
    models, digest = {}, hashlib.sha256()
    for path in sorted(SCHEMAS.glob("*.schema.json")):
        raw = path.read_bytes()
        # 换行格式不影响类型合同。
        schema = json.loads(raw)
        digest.update(path.name.encode() + json.dumps(schema, sort_keys=True).encode())
        for name, model in schema.get("definitions", {}).items():
            if name in models and typename(models[name], "ts") != typename(model, "ts"):
                raise ValueError("conflicting shared definition: " + name)
            models[name] = model
        models[schema["title"]] = schema
    header = (
        "由 sdks/python/tools/generate_protocol.py 生成，请勿手改。Schema SHA256: "
        + digest.hexdigest()
    )
    ts = [
        "// " + header,
        "// prettier-ignore",
        "export type JsonValue = null | boolean | number | string | JsonValue[] | "
        "{ [key: string]: JsonValue };",
        "",
    ]
    py = [
        "# " + header,
        "from __future__ import annotations",
        "",
        "from dataclasses import dataclass, fields, is_dataclass",
        "from typing import Any, Dict, List, Optional, Union",
        "",
        "",
        "class ProtocolModel:",
        "    def to_wire(self):",
        "        def convert(value):",
        "            if is_dataclass(value):",
        "                return {item.name: convert(getattr(value, item.name))",
        "                        for item in fields(value)",
        "                        if getattr(value, item.name) is not None}",
        "            if isinstance(value, list):",
        "                return [convert(item) for item in value]",
        "            if isinstance(value, dict):",
        "                return {key: convert(item) for key, item in value.items()}",
        "            return value",
        "        return convert(self)",
        "",
    ]
    for name, model in sorted(models.items()):
        ts.extend(
            ["// prettier-ignore", "export type " + name + " = " + typename(model, "ts") + ";"]
        )
        if model.get("type") == "object" and "properties" in model:
            py.extend(["", "@dataclass", "class " + name + "(ProtocolModel):"])
            required = model.get("required", [])
            props = model["properties"]
            for key in sorted(props, key=lambda key: (key not in required, key)):
                annotation = typename(props[key], "py")
                if key not in required:
                    annotation = "Optional[" + annotation + "] = None"
                py.append("    " + key + ": " + annotation)
            if not props:
                py.append("    pass")
        else:
            py.extend(["", name + " = " + typename(model, "py")])
    return {
        ROOT / "sdks/typescript/src/protocol.generated.ts": "\n".join(ts) + "\n",
        ROOT / "sdks/python/src/hub_sdk/protocol_generated.py": "\n".join(py) + "\n",
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    for path, content in generate().items():
        if args.check:
            if not path.exists() or path.read_text(encoding="utf-8") != content:
                raise SystemExit("generated protocol types are stale: " + str(path))
        else:
            # 固定 LF，确保 Windows 上重新生成后仍满足 TypeScript 格式检查。
            with path.open("w", encoding="utf-8", newline="\n") as stream:
                stream.write(content)
        print(path.relative_to(ROOT))


if __name__ == "__main__":
    main()
