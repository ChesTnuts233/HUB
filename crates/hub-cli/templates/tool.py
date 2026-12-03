import json
import os
import socket

tool_id = "__TOOL_ID__"
oneshot = __ONESHOT__
host, port = os.environ["HUB_ENDPOINT"].rsplit(":", 1)
connection = socket.create_connection((host, int(port)))
reader = connection.makefile("rb")

def send(message):
    connection.sendall(json.dumps(message, separators=(",", ":")).encode("utf-8") + b"\n")

def receive():
    line = reader.readline()
    return json.loads(line) if line else None

send({"jsonrpc": "2.0", "id": 1, "method": "hub.hello", "params": {
    "token": os.environ["HUB_TOKEN"], "tool_id": tool_id,
    "version": {"major": 1, "minor": 0}
}})
if receive().get("error"):
    raise RuntimeError("HUB handshake failed")
send({"jsonrpc": "2.0", "id": 2, "method": "hub.register", "params": {"provides": [
    {"name": "ping", "description": "Example capability", "streaming": False}
]}})
if receive().get("error"):
    raise RuntimeError("HUB capability registration failed")
while True:
    request = receive()
    if request is None:
        break
    if request.get("method") == "tool.invoke":
        payload = request.get("params", {}).get("input", {})
        send({"jsonrpc": "2.0", "id": request["id"],
              "result": {"output": {"pong": True, "input": payload}}})
        if oneshot:
            break
connection.close()
