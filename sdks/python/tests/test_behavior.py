"""标准库验收：所有 mock/socket 都有期限，不依赖 pytest。"""
import asyncio
import importlib.util
import io
import json
import queue
import socket
import tempfile
import threading
import time
import unittest
from pathlib import Path

from hub_sdk import HubClient, HubError, MainThreadScheduler, _Connection


def send(stream, message):
    stream.write(json.dumps(dict(jsonrpc="2.0", **message)).encode() + b"\n")
    stream.flush()


def receive(stream):
    line = stream.readline()
    if not line:
        raise EOFError("fixture peer closed")
    return json.loads(line)


def hello(stream, token="token", session="s"):
    request = receive(stream)
    if request["method"] != "hub.hello" or request["params"]["token"] != token:
        raise AssertionError(request)
    send(
        stream,
        {
            "id": request["id"],
            "result": {"session_id": session, "version": {"major": 1, "minor": 0}},
        },
    )
    registration = receive(stream)
    if registration["method"] != "hub.register":
        raise AssertionError(registration)
    send(stream, {"id": registration["id"], "result": {}})
    return registration


class Fixture:
    def __init__(self, function):
        self.listener = socket.socket()
        self.listener.bind(("127.0.0.1", 0))
        self.listener.listen(1)
        self.listener.settimeout(4)
        self.endpoint = "127.0.0.1:" + str(self.listener.getsockname()[1])
        self.port = self.listener.getsockname()[1]
        self.errors = queue.Queue()
        self.function = function
        self.thread = threading.Thread(target=self.run, daemon=True)

    def start(self):
        self.thread.start()
        return self

    def run(self):
        try:
            connection, _ = self.listener.accept()
            connection.settimeout(4)
            with connection, connection.makefile("rwb") as stream:
                self.function(stream)
        except Exception as error:
            self.errors.put(error)
        finally:
            self.listener.close()

    def finish(self):
        self.thread.join(5)
        if self.thread.is_alive():
            raise AssertionError("fixture did not finish")
        if not self.errors.empty():
            raise self.errors.get()


class BehaviorTests(unittest.TestCase):
    def client(self, fixture, **options):
        client = HubClient(
            endpoint=fixture.endpoint, token="token", tool_id="com.example.py", **options
        )
        self.addCleanup(client.close)
        return client

    def test_stream_backpressure_times_out_and_rejects_reuse(self):
        release = threading.Event()

        class BlockedWriter:
            def write(self, data):
                if not release.wait(1):
                    raise TimeoutError("fixture writer was not released")
                return len(data)

            def flush(self):
                pass

        # 使用受控流制造背压，避免依赖各平台内核套接字缓冲区大小。
        connection = _Connection(io.BytesIO(), BlockedWriter(), 1024)
        started = time.monotonic()
        try:
            with self.assertRaises(HubError) as error:
                connection.send({"data": "blocked"}, timeout=0.03)
            self.assertEqual(error.exception.code, -32004)
            self.assertLess(time.monotonic() - started, 0.5)
            with self.assertRaises(ConnectionError):
                connection.send({"data": "next"})
        finally:
            connection.close()
            release.set()
        connection._writer_thread.join(1)
        self.assertFalse(connection._writer_thread.is_alive())

    def test_partial_stream_writes_preserve_complete_frame(self):
        output = io.BytesIO()

        class PartialWriter:
            def write(self, data):
                return output.write(data[:3])

            def flush(self):
                pass

        connection = _Connection(io.BytesIO(), PartialWriter(), 1024)
        try:
            connection.send({"jsonrpc": "2.0", "method": "example"})
            self.assertEqual(output.getvalue(), b'{"jsonrpc":"2.0","method":"example"}\n')
        finally:
            connection.close()
        connection._writer_thread.join(1)
        self.assertFalse(connection._writer_thread.is_alive())

    def test_close_during_registration_cannot_restore_ready_state(self):
        registered, release = threading.Event(), threading.Event()
        errors = queue.Queue()

        def server(stream):
            hello(stream)
            self.assertEqual(stream.readline(), b"")

        fixture = Fixture(server).start()
        client = self.client(fixture)
        exchange = client._exchange

        def paused_exchange(connection, method, params, deferred, deadline):
            result = exchange(connection, method, params, deferred, deadline)
            if method == "hub.register":
                registered.set()
                if not release.wait(2):
                    raise TimeoutError("registration fixture was not released")
            return result

        client._exchange = paused_exchange

        def connect():
            try:
                client.connect()
            except Exception as error:
                errors.put(error)

        thread = threading.Thread(target=connect, daemon=True)
        thread.start()
        try:
            self.assertTrue(registered.wait(2))
            client.close()
        finally:
            release.set()
            thread.join(3)
        self.assertFalse(thread.is_alive())
        # Windows 上关闭后 settimeout 也可能先抛出 OSError(10038)。
        self.assertIsInstance(errors.get(timeout=1), OSError)
        self.assertFalse(client.wait_connected(timeout=0.01))
        fixture.finish()

    def test_handshake_rejects_incompatible_version_and_preserves_authentication_error(self):
        for deny in (False, True):

            def server(stream):
                request = receive(stream)
                if deny:
                    send(
                        stream,
                        {
                            "id": request["id"],
                            "error": {
                                "code": -32003,
                                "message": "denied",
                                "data": {"reason": "token"},
                            },
                        },
                    )
                else:
                    send(
                        stream,
                        {
                            "id": request["id"],
                            "result": {"session_id": "s", "version": {"major": 2, "minor": 0}},
                        },
                    )
                self.assertEqual(stream.readline(), b"")

            fixture = Fixture(server).start()
            client = self.client(fixture)
            with self.assertRaises(HubError) as error:
                client.connect()
            self.assertEqual(error.exception.code, -32003 if deny else -32009)
            if deny:
                self.assertEqual(error.exception.data, {"reason": "token"})
            fixture.finish()

    def test_calls_progress_logs_events_and_error_mapping(self):
        def server(stream):
            hello(stream)
            request = receive(stream)
            self.assertEqual(request["method"], "hub.event.subscribe")
            send(stream, {"id": request["id"], "result": {}})
            send(
                stream,
                {
                    "method": "$/event",
                    "params": {"topic": "done.ok", "publisher": "other", "data": 7},
                },
            )
            request = receive(stream)
            call_id = str(request["id"])
            send(
                stream,
                {"method": "$/progress", "params": {"invocation_id": call_id, "progress": 0.5}},
            )
            send(
                stream,
                {
                    "method": "$/log",
                    "params": {"invocation_id": call_id, "level": "info", "message": "log"},
                },
            )
            send(stream, {"id": request["id"], "result": {"output": {"ok": True}}})
            request = receive(stream)
            send(
                stream,
                {
                    "id": request["id"],
                    "error": {"code": -32003, "message": "denied", "data": {"scope": "test"}},
                },
            )
            self.assertEqual(stream.readline(), b"")

        fixture = Fixture(server).start()
        client = self.client(fixture).connect()
        events, progress, logs = queue.Queue(), queue.Queue(), queue.Queue()
        client.subscribe_event("done.*", events.put)
        self.assertEqual(
            client.call(
                "other.echo", {}, progress=lambda value, _message: progress.put(value), log=logs.put
            ),
            {"ok": True},
        )
        self.assertEqual(events.get(timeout=2), 7)
        self.assertEqual(progress.get(timeout=2), 0.5)
        self.assertEqual(logs.get(timeout=2)["message"], "log")
        with self.assertRaises(HubError) as error:
            client.call("other.echo", {})
        self.assertEqual((error.exception.code, error.exception.data), (-32003, {"scope": "test"}))
        self.assertFalse(client._progress)
        client.close()
        fixture.finish()

    def test_timeout_cancel_late_response_and_disconnect_fail_waiters(self):
        def server(stream):
            hello(stream)
            for _ in range(2):
                request = receive(stream)
                cancel = receive(stream)
                self.assertEqual(cancel["method"], "hub.cancel")
                self.assertEqual(cancel["params"]["invocation_id"], str(request["id"]))
                send(stream, {"id": request["id"], "result": {"output": "late"}})
            receive(stream)

        fixture = Fixture(server).start()
        client = self.client(fixture).connect()
        with self.assertRaises(HubError) as error:
            client.call("other.wait", {}, timeout=0.03)
        self.assertEqual(error.exception.code, -32004)
        cancelled = threading.Event()
        timer = threading.Timer(0.03, cancelled.set)
        timer.start()
        with self.assertRaises(HubError) as error:
            client.call("other.wait", {}, timeout=2, cancellation=cancelled)
        timer.join(1)
        self.assertEqual(error.exception.code, -32005)
        started = time.monotonic()
        with self.assertRaises(HubError) as error:
            client.call("other.wait", {}, timeout=3)
        self.assertEqual(error.exception.code, -32008)
        self.assertLess(time.monotonic() - started, 1)
        fixture.finish()
        self.assertFalse(client._pending)

    def test_provider_receives_cancel_and_runs_nested_call_without_blocking_reader(self):
        def server(stream):
            registration = hello(stream)
            self.assertEqual(registration["params"]["provides"][0]["name"], "nested.echo")
            send(
                stream,
                {
                    "id": "provider-id",
                    "method": "tool.invoke",
                    "params": {
                        "invocation_id": "provider",
                        "capability": "com.example.py.nested.echo",
                        "input": {},
                    },
                },
            )
            self.assertEqual(receive(stream)["method"], "$/progress")
            self.assertEqual(receive(stream)["method"], "$/log")
            nested = receive(stream)
            self.assertEqual(nested["method"], "hub.invoke")
            send(stream, {"id": nested["id"], "result": {"output": 8}})
            send(stream, {"method": "tool.cancel", "params": {"invocation_id": "provider"}})
            response = receive(stream)
            self.assertEqual(response["id"], "provider-id")
            self.assertEqual(response["error"]["code"], -32005)
            self.assertEqual(stream.readline(), b"")

        fixture = Fixture(server).start()
        client = self.client(fixture)

        @client.capability("nested.echo", streaming=True)
        def handler(_input, context):
            context.progress(0.5)
            context.log("info", "nested")
            self.assertEqual(client.call("other.echo", {}), 8)
            self.assertTrue(context._cancellation.wait(2))
            context.raise_if_cancelled()

        client.connect(once=True)
        client.serve_forever(once=True)
        fixture.finish()

    def test_reconnect_uses_new_endpoint_token_and_restores_registration_subscription(self):
        root = Path(__file__).resolve().parents[3] / "target/test-tmp"
        with tempfile.TemporaryDirectory(prefix="06-sdk-", dir=str(root)) as directory:
            endpoint = Path(directory) / "endpoint.json"
            restart = threading.Event()
            final = threading.Event()

            def second_server(stream):
                registration = hello(stream, "new", "second")
                self.assertEqual(registration["params"]["provides"][0]["name"], "echo")
                subscription = receive(stream)
                self.assertEqual(subscription["params"]["topic"], "done.*")
                send(
                    stream,
                    {
                        "id": 900,
                        "method": "tool.invoke",
                        "params": {"invocation_id": "900", "capability": "echo", "input": 9},
                    },
                )
                # 能力调用与订阅确认交错时，先完成恢复，再执行处理器。
                send(stream, {"id": subscription["id"], "result": {}})
                self.assertEqual(receive(stream)["result"]["output"], 9)
                final.set()
                self.assertEqual(stream.readline(), b"")

            second = Fixture(second_server).start()

            def first_server(stream):
                hello(stream, "old", "first")
                subscription = receive(stream)
                send(stream, {"id": subscription["id"], "result": {}})
                self.assertTrue(restart.wait(2))
                endpoint.write_text(
                    json.dumps({"port": second.port, "token": "new"}), encoding="utf-8"
                )

            first = Fixture(first_server).start()
            endpoint.write_text(json.dumps({"port": first.port, "token": "old"}), encoding="utf-8")
            client = HubClient(endpoint=str(endpoint), tool_id="com.example.py", reconnect=True)
            self.addCleanup(client.close)
            client.add_capability("echo", lambda payload, _context: payload)
            client.connect()
            client.subscribe_event("done.*", lambda _data: None)
            restart.set()
            self.assertTrue(final.wait(3))
            self.assertEqual(client.session_id, "second")
            client.close()
            first.finish()
            second.finish()

    def test_main_thread_scheduler_dispatches_handler_and_rejects_wrong_drain_thread(self):
        scheduler = MainThreadScheduler()
        invoked = threading.Event()
        threads = []

        def server(stream):
            hello(stream)
            send(
                stream,
                {
                    "id": 90,
                    "method": "tool.invoke",
                    "params": {"invocation_id": "90", "capability": "echo", "input": 3},
                },
            )
            self.assertEqual(receive(stream)["result"]["output"], 3)
            self.assertEqual(stream.readline(), b"")

        fixture = Fixture(server).start()
        client = self.client(fixture, scheduler=scheduler)

        def handler(payload, _context):
            threads.append(threading.get_ident())
            invoked.set()
            return payload

        client.add_capability("echo", handler)
        client.connect()
        end = time.monotonic() + 2
        while not invoked.is_set() and time.monotonic() < end:
            scheduler.drain()
            time.sleep(0.001)
        self.assertEqual(threads, [threading.get_ident()])
        result = queue.Queue()

        def wrong_thread():
            try:
                scheduler.drain()
            except RuntimeError as error:
                result.put(error)

        worker = threading.Thread(target=wrong_thread)
        worker.start()
        worker.join(1)
        self.assertIsInstance(result.get(timeout=1), RuntimeError)
        client.close()
        fixture.finish()

    def test_async_cancel_propagates_to_wire(self):
        requested = threading.Event()

        def server(stream):
            hello(stream)
            receive(stream)
            requested.set()
            self.assertEqual(receive(stream)["method"], "hub.cancel")
            self.assertEqual(stream.readline(), b"")

        fixture = Fixture(server).start()
        client = self.client(fixture).connect()

        async def run():
            task = asyncio.ensure_future(client.call_async("other.wait", {}, timeout=2))
            while not requested.is_set():
                await asyncio.sleep(0.001)
            task.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await task
            await asyncio.sleep(0.05)

        asyncio.run(run())
        client.close()
        fixture.finish()

    def test_stdio_uses_supplied_streams(self):
        local, remote = socket.socketpair()
        local.settimeout(3)
        remote.settimeout(3)
        errors = queue.Queue()

        def server():
            try:
                with remote, remote.makefile("rwb") as stream:
                    hello(stream)
                    call = receive(stream)
                    send(stream, {"id": call["id"], "result": {"output": "stdio"}})
                    stream.readline()
            except Exception as error:
                errors.put(error)

        thread = threading.Thread(target=server, daemon=True)
        thread.start()
        with local, local.makefile("rb") as reader, local.makefile("wb") as writer:
            client = HubClient(
                endpoint="stdio", token="token", tool_id="com.example.py", streams=(reader, writer)
            )
            client.connect()
            self.assertEqual(client.call("other.echo", {}), "stdio")
            client.close()
            local.shutdown(socket.SHUT_RDWR)
        thread.join(4)
        self.assertFalse(thread.is_alive())
        if not errors.empty():
            raise errors.get()


def load_tests(loader, suite, _pattern):
    # 旧函数式用例也纳入标准库执行器，避免 unittest 报告零测试。
    path = Path(__file__).with_name("test_client.py")
    spec = importlib.util.spec_from_file_location("legacy_sdk_tests", str(path))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    for name in sorted(vars(module)):
        if name.startswith("test_"):
            suite.addTest(unittest.FunctionTestCase(getattr(module, name)))
    return suite
