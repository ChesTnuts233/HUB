import json
import os
import socket


def send(writer, message):
    writer.write(json.dumps(message, separators=(",", ":")) + "\n")
    writer.flush()


def receive(reader):
    line = reader.readline()
    if not line:
        raise RuntimeError("HUB disconnected during cross-runtime call")
    return json.loads(line)


endpoint = os.environ["HUB_ENDPOINT"]
token = os.environ["HUB_TOKEN"]
tool_id = os.environ["HUB_TOOL_ID"]
with open(os.environ["HUB_TEST_CROSS_TOKEN"], "w", encoding="utf-8") as token_file:
    token_file.write(token)
with open(os.environ["HUB_TEST_CROSS_PID"], "w", encoding="utf-8") as pid_file:
    pid_file.write(str(os.getpid()))
host, port = endpoint.rsplit(":", 1)
with socket.create_connection((host, int(port)), timeout=20) as connection:
    connection.settimeout(20)
    reader = connection.makefile("r", encoding="utf-8")
    writer = connection.makefile("w", encoding="utf-8")
    send(
        writer,
        {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "hub.hello",
            "params": {
                "token": token,
                "tool_id": tool_id,
                "version": {"major": 1, "minor": 0},
            },
        },
    )
    receive(reader)
    send(
        writer,
        {
            "jsonrpc": "2.0",
            "id": 2,
            "method": "hub.register",
            "params": {
                "provides": [
                    {"name": "run", "description": "Python oneshot", "streaming": False}
                ]
            },
        },
    )
    receive(reader)
    send(
        writer,
        {
            "jsonrpc": "2.0",
            "id": 3,
            "method": "hub.invoke",
            "params": {
                "capability": "com.example.exe.run",
                "input": {"requested_by": "python-oneshot"},
                "timeout_ms": 15000,
            },
        },
    )

    initial_call = None
    callback_completed = False
    exe_result = None
    while initial_call is None or not callback_completed or exe_result is None:
        message = receive(reader)
        if message.get("method") == "tool.invoke":
            invocation = message.get("params", {})
            if invocation.get("input", {}).get("callback") is True:
                send(
                    writer,
                    {
                        "jsonrpc": "2.0",
                        "id": message["id"],
                        "result": {"output": {"python_callback": "received"}},
                    },
                )
                callback_completed = True
            else:
                initial_call = message["id"]
        elif message.get("id") == 3 and "result" in message:
            exe_result = message["result"]
        elif message.get("id") == 3 and "error" in message:
            raise RuntimeError(message["error"].get("message", "exe call failed"))

    result = {"python_called_exe": exe_result, "python_callback_completed": callback_completed}
    send(
        writer,
        {"jsonrpc": "2.0", "id": initial_call, "result": {"output": result}},
    )
    with open(os.environ["HUB_TEST_CROSS_RESULT"], "w", encoding="utf-8") as output:
        json.dump(result, output)
