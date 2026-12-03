import json
import socket
import threading

from hub_sdk import HubClient, MainThreadScheduler


def _send(stream, value):
    stream.write(json.dumps(value).encode("utf-8") + b"\n")
    stream.flush()


def test_handshake_register_and_receive_tool_invoke():
    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    endpoint = f"127.0.0.1:{listener.getsockname()[1]}"
    observed = {}

    def serve():
        connection, _ = listener.accept()
        stream = connection.makefile("rwb")
        hello = json.loads(stream.readline())
        assert hello["method"] == "hub.hello"
        observed["tool_id"] = hello["params"]["tool_id"]
        _send(
            stream,
            {
                "jsonrpc": "2.0",
                "result": {"session_id": "session-1", "version": {"major": 1, "minor": 0}},
                "id": hello["id"],
            },
        )
        register = json.loads(stream.readline())
        assert register["method"] == "hub.register"
        observed["provides"] = register["params"]["provides"]
        _send(stream, {"jsonrpc": "2.0", "result": {}, "id": register["id"]})
        _send(
            stream,
            {
                "jsonrpc": "2.0",
                "method": "tool.invoke",
                "params": {
                    "invocation_id": "inv-1",
                    "capability": "com.example.tool.echo",
                    "input": {"value": 3},
                },
                "id": 19,
            },
        )
        progress = json.loads(stream.readline())
        assert progress["method"] == "$/progress"
        response = json.loads(stream.readline())
        observed["output"] = response["result"]["output"]
        connection.close()
        listener.close()

    server = threading.Thread(target=serve)
    server.start()
    client = HubClient(endpoint=endpoint, token="token", tool_id="com.example.tool")

    @client.capability("echo", description="Echo input")
    def echo(payload, context):
        context.progress(0.5, "half")
        return payload

    client.connect()
    server.join(timeout=3)
    assert not server.is_alive()
    assert observed["tool_id"] == "com.example.tool"
    assert observed["provides"][0]["name"] == "echo"
    assert observed["output"] == {"value": 3}
    client.close()


def test_main_thread_scheduler_drains_queued_callback():
    scheduler = MainThreadScheduler()
    event, result = scheduler.submit(lambda value: value * 2, 21)
    assert scheduler.drain() == 1
    assert event.is_set()
    assert result["value"] == 42


def test_oneshot_provider_exits_after_first_invocation():
    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    endpoint = f"127.0.0.1:{listener.getsockname()[1]}"
    ready = threading.Event()
    observed = {}

    def serve():
        connection, _ = listener.accept()
        stream = connection.makefile("rwb")
        hello = json.loads(stream.readline())
        _send(
            stream,
            {
                "jsonrpc": "2.0",
                "result": {"session_id": "s", "version": {"major": 1, "minor": 0}},
                "id": hello["id"],
            },
        )
        registration = json.loads(stream.readline())
        _send(stream, {"jsonrpc": "2.0", "result": {}, "id": registration["id"]})
        ready.wait(2)
        _send(
            stream,
            {
                "jsonrpc": "2.0",
                "method": "tool.invoke",
                "params": {"invocation_id": "1", "capability": "oneshot", "input": {}},
                "id": 19,
            },
        )
        observed["response"] = json.loads(stream.readline())["result"]["output"]
        observed["closed"] = stream.readline() == b""
        connection.close()
        listener.close()

    server = threading.Thread(target=serve)
    server.start()
    client = HubClient(endpoint=endpoint, token="token", tool_id="com.example.oneshot")
    client.add_capability("oneshot", lambda _payload, _context: {"ok": True})
    client.connect()
    serving = threading.Thread(target=client.serve_forever, kwargs={"once": True})
    serving.start()
    ready.set()
    server.join(timeout=3)
    serving.join(timeout=3)
    assert not server.is_alive()
    assert not serving.is_alive()
    assert observed == {"response": {"ok": True}, "closed": True}
