"""外部插件骨架：stdio 仅传协议，业务日志使用 stderr。"""
import json
import os
import sys

_store = {}


def send(message):
    sys.stdout.write(json.dumps(message, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def receive():
    line = sys.stdin.readline()
    if not line:
        raise SystemExit(1)
    return json.loads(line)


def operate(extension, operation, payload):
    # 替换为业务实现；不支持的操作必须显式报错。
    if extension == "source":
        if operation == "list":
            return {"items": []}
        if operation == "install":
            raise LookupError("tool is unavailable")
    elif extension == "middleware" and operation == "before_invoke":
        return {"allow": True}
    elif extension == "data_provider":
        namespace = _store.setdefault(payload.get("tool_id"), {})
        key = payload.get("key")
        if operation == "set":
            namespace[key] = payload.get("value")
            return {}
        if operation == "get":
            return {"value": namespace.get(key)}
        if operation == "query":
            prefix = (payload.get("query") or {}).get("prefix", "")
            return {
                "items": [
                    {"key": k, "value": v}
                    for k, v in namespace.items()
                    if k.startswith(prefix)
                ]
            }
    elif extension == "runtime":
        if operation == "ensure_running":
            raise LookupError("runtime skeleton has no installed tool")
        if operation == "after_invoke":
            return {}
    elif extension == "transport" and operation in (
        "send",
        "receive",
        "close",
        "accept",
    ):
        raise LookupError("transport skeleton has no connection")
    elif extension == "gateway" and operation in ("serve.start", "serve.stop"):
        return {}
    raise NotImplementedError("unsupported extension operation")


send(
    {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "plugin.hello",
        "params": {
            "token": os.environ["HUB_PLUGIN_TOKEN"],
            "plugin_id": os.environ["HUB_PLUGIN_ID"],
            "version": os.environ["HUB_PLUGIN_VERSION"],
            "protocol": {"major": 1, "minor": 0},
        },
    }
)
receive()
send(
    {
        "jsonrpc": "2.0",
        "id": 2,
        "method": "plugin.describe",
        "params": {
            "implementations": json.loads(os.environ["HUB_PLUGIN_IMPLEMENTATIONS"])
        },
    }
)
receive()
while True:
    request = receive()
    method = request.get("method")
    if method == "plugin.lifecycle":
        send({"jsonrpc": "2.0", "id": request["id"], "result": {}})
        if request.get("params", {}).get("action") == "stop":
            break
    elif method == "plugin.extension.invoke":
        params = request.get("params", {})
        try:
            output = operate(
                params.get("extension"),
                params.get("operation"),
                params.get("input") or {},
            )
            send({"jsonrpc": "2.0", "id": request["id"], "result": {"output": output}})
        except (LookupError, NotImplementedError) as error:
            send(
                {
                    "jsonrpc": "2.0",
                    "id": request["id"],
                    "error": {
                        "code": -32601
                        if isinstance(error, NotImplementedError)
                        else -32001,
                        "message": str(error),
                    },
                }
            )
    elif request.get("id") is not None:
        send(
            {
                "jsonrpc": "2.0",
                "id": request["id"],
                "error": {"code": -32601, "message": "method not found"},
            }
        )
