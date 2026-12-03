# HUB Python SDK 单文件分发；MIT。由 tools/build_single_file.py 生成。
# 由 sdks/python/tools/generate_protocol.py 生成，请勿手改。Schema SHA256: 47e821d4f9adeb194820553ffda20725374a4541f34705d11d800dc0dbcccd81
from __future__ import annotations

from dataclasses import dataclass, fields, is_dataclass
from typing import Any, Dict, List, Optional, Union


class ProtocolModel:
    def to_wire(self):
        def convert(value):
            if is_dataclass(value):
                return {item.name: convert(getattr(value, item.name))
                        for item in fields(value)
                        if getattr(value, item.name) is not None}
            if isinstance(value, list):
                return [convert(item) for item in value]
            if isinstance(value, dict):
                return {key: convert(item) for key, item in value.items()}
            return value
        return convert(self)


AdminEmptyParams = Dict[str, Any]

@dataclass
class AdminPluginSetParams(ProtocolModel):
    enabled: bool
    id: str

@dataclass
class AdminPluginStatus(ProtocolModel):
    desired_enabled: bool
    effective_enabled: bool
    id: str
    runtime_state: str
    config_override: Optional[Union[bool, None]] = None
    error: Optional[Union[str, None]] = None

@dataclass
class AdminStatusResult(ProtocolModel):
    connected_tools: List[str]
    idle_timeout_ms: int
    log_level: str
    plugins: List['AdminPluginStatus']

@dataclass
class CancelParams(ProtocolModel):
    invocation_id: str

@dataclass
class CapabilityDescriptor(ProtocolModel):
    description: str
    name: str
    streaming: Optional[bool] = None

@dataclass
class CatalogDescribeParams(ProtocolModel):
    capability: str

@dataclass
class CatalogDescribeResult(ProtocolModel):
    capability: str
    description: str
    input_schema: Any
    output_schema: Any

@dataclass
class CatalogEntry(ProtocolModel):
    id: str
    name: str
    description: Optional[Union[str, None]] = None

@dataclass
class CatalogListParams(ProtocolModel):
    category: Optional[Union[str, None]] = None

@dataclass
class CatalogListResult(ProtocolModel):
    items: List['CatalogEntry']

@dataclass
class DataGetParams(ProtocolModel):
    key: str

@dataclass
class DataQueryParams(ProtocolModel):
    query: Any

@dataclass
class DataQueryResult(ProtocolModel):
    items: List[Any]

@dataclass
class DataSetParams(ProtocolModel):
    key: str
    value: Any

@dataclass
class Dependencies(ProtocolModel):
    python: Optional[List[str]] = None
    tools: Optional[List[str]] = None

ErrorCode = str

@dataclass
class ErrorResponse(ProtocolModel):
    error: 'RpcError'
    jsonrpc: str
    id: Optional[Union['RequestId', None]] = None

@dataclass
class EventConfig(ProtocolModel):
    publishes: Optional[List[str]] = None
    subscribes: Optional[List[str]] = None

@dataclass
class EventParams(ProtocolModel):
    data: Any
    publisher: str
    topic: str

@dataclass
class EventPublishParams(ProtocolModel):
    data: Any
    topic: str

@dataclass
class EventSubscribeParams(ProtocolModel):
    topic: str

@dataclass
class ExtensionInvokeParams(ProtocolModel):
    extension: 'ExtensionPoint'
    implementation_id: str
    operation: str
    input: Optional[Any] = None

@dataclass
class ExtensionInvokeResult(ProtocolModel):
    output: Optional[Any] = None

ExtensionPoint = str

@dataclass
class HelloParams(ProtocolModel):
    token: str
    tool_id: str
    version: 'ProtocolVersion'

@dataclass
class HelloResult(ProtocolModel):
    session_id: str
    version: 'ProtocolVersion'

@dataclass
class InvokeParams(ProtocolModel):
    capability: str
    input: Any
    timeout_ms: Optional[Union[int, None]] = None

@dataclass
class InvokeResult(ProtocolModel):
    output: Any

@dataclass
class LogParams(ProtocolModel):
    invocation_id: str
    level: str
    message: str

Message = Union['Request_for_AnyValue', 'Response_for_AnyValue', 'ErrorResponse']

@dataclass
class PluginDescribeParams(ProtocolModel):
    implementations: List['PluginImplementationDescriptor']

@dataclass
class PluginHelloParams(ProtocolModel):
    plugin_id: str
    protocol: 'ProtocolVersion'
    token: str
    version: str

@dataclass
class PluginHelloResult(ProtocolModel):
    protocol: 'ProtocolVersion'
    session_id: str

@dataclass
class PluginImplementation(ProtocolModel):
    extension: 'ExtensionPoint'
    id: str
    priority: Optional[int] = None

@dataclass
class PluginImplementationDescriptor(ProtocolModel):
    extension: 'ExtensionPoint'
    id: str
    priority: int

@dataclass
class PluginInfo(ProtocolModel):
    id: str
    name: str
    version: str
    dependencies: Optional[List[str]] = None
    description: Optional[str] = None

PluginLifecycleAction = str

@dataclass
class PluginLifecycleParams(ProtocolModel):
    action: 'PluginLifecycleAction'

@dataclass
class PluginManifest(ProtocolModel):
    entry: str
    implements: List['PluginImplementation']
    plugin: 'PluginInfo'
    runtime: Optional['PluginRuntimeKind'] = None
    ui: Optional[List['UiContribution']] = None

PluginRuntimeKind = str

@dataclass
class ProgressParams(ProtocolModel):
    invocation_id: str
    progress: float
    message: Optional[Union[str, None]] = None

@dataclass
class ProtocolVersion(ProtocolModel):
    major: int
    minor: int

@dataclass
class ProvidedCapability(ProtocolModel):
    input: str
    name: str
    output: str
    description: Optional[str] = None
    streaming: Optional[bool] = None
    suggest_ai: Optional[bool] = None
    timeout_ms: Optional[Union[int, None]] = None

@dataclass
class RegisterParams(ProtocolModel):
    provides: List['CapabilityDescriptor']

RequestId = Union[int, str]

@dataclass
class Request_for_AnyValue(ProtocolModel):
    jsonrpc: str
    method: str
    id: Optional[Union['RequestId', None]] = None
    params: Optional[Any] = None

@dataclass
class RequiredCapability(ProtocolModel):
    capability: str
    version: str
    optional: Optional[bool] = None

@dataclass
class Response_for_AnyValue(ProtocolModel):
    id: 'RequestId'
    jsonrpc: str
    result: Any

@dataclass
class RpcError(ProtocolModel):
    code: int
    message: str
    data: Optional[Any] = None

RunMode = str

@dataclass
class RuntimeConfig(ProtocolModel):
    entry: str
    kind: 'RuntimeKind'
    mode: 'RunMode'
    host: Optional[Union[str, None]] = None
    host_versions: Optional[Union[str, None]] = None
    max_concurrency: Optional[Union[int, None]] = None
    python: Optional[Union[str, None]] = None
    transport: Optional[Union['RuntimeTransport', None]] = None

RuntimeKind = str

RuntimeTransport = str

@dataclass
class ShutdownParams(ProtocolModel):
    reason: Optional[Union[str, None]] = None

@dataclass
class ToolCancelParams(ProtocolModel):
    invocation_id: str

@dataclass
class ToolInfo(ProtocolModel):
    id: str
    name: str
    version: str
    category: Optional[Union[str, None]] = None
    description: Optional[str] = None
    platforms: Optional[List[str]] = None

@dataclass
class ToolInvokeParams(ProtocolModel):
    capability: str
    input: Any
    invocation_id: str

@dataclass
class ToolManifest(ProtocolModel):
    runtime: 'RuntimeConfig'
    tool: 'ToolInfo'
    dependencies: Optional['Dependencies'] = None
    events: Optional['EventConfig'] = None
    provides: Optional[List['ProvidedCapability']] = None
    requires: Optional[List['RequiredCapability']] = None

@dataclass
class UiContribution(ProtocolModel):
    entry: str
    id: str
    kind: str
    title: str

"""HUB JSON-RPC SDK，仅依赖标准库，兼容 Python 3.7+。"""
import asyncio
import json
import os
import queue
import socket
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


__version__ = "0.1.0"


class HubError(Exception):
    """保留协议错误码和结构化详情。"""

    def __init__(self, code, message, data=None):
        super().__init__(message)
        self.code, self.data = code, data


class _Connection:
    def __init__(self, reader, writer, max_bytes, sock=None):
        self.reader, self.writer, self.socket = reader, writer, sock
        self.max_bytes, self.lock = max_bytes, threading.Lock()
        self.closed = False
        self._outbox = queue.Queue(maxsize=16)
        self._writer_thread = threading.Thread(
            target=self._write_loop, daemon=True, name="hub-sdk-writer"
        )
        self._writer_thread.start()

    def send(self, message, timeout=10, cancellation=None):
        data = json.dumps(message, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
        if len(data) > self.max_bytes:
            raise ValueError("HUB frame exceeds configured maximum")
        deadline = time.monotonic() + timeout
        item = {"data": data + b"\n", "event": threading.Event(), "error": None}

        def check():
            if cancellation is not None and cancellation.is_set():
                self.close()
                raise HubError(-32005, "调用已取消")
            if time.monotonic() >= deadline:
                # 发送可能已写出半帧；关闭连接，不再在同一连接发送新帧。
                self.close()
                raise HubError(-32004, "HUB 发送超时")
            if self.closed:
                raise ConnectionError("HUB connection closed")

        while True:
            check()
            try:
                self._outbox.put(item, timeout=0.01)
                break
            except queue.Full:
                pass
        while not item["event"].wait(0.01):
            check()
        if item["error"]:
            raise item["error"]

    def _write_loop(self):
        while not self.closed:
            try:
                item = self._outbox.get(timeout=0.05)
            except queue.Empty:
                continue
            try:
                if self.closed:
                    raise ConnectionError("HUB connection closed")
                if self.socket:
                    self.socket.sendall(item["data"])
                else:
                    data = item["data"]
                    while data:
                        count = self.writer.write(data)
                        if not count:
                            raise ConnectionError("HUB stream made no write progress")
                        data = data[count:]
                    self.writer.flush()
            except Exception as error:
                item["error"] = error
                self.close()
            finally:
                item["event"].set()

    def read(self):
        line = self.reader.readline(self.max_bytes + 2)
        if not line:
            raise ConnectionError("HUB connection closed")
        if not line.endswith(b"\n") or len(line) - 1 > self.max_bytes:
            raise ValueError("invalid or oversized HUB frame")
        message = json.loads(line.decode("utf-8"))
        if not isinstance(message, dict) or message.get("jsonrpc") != "2.0":
            raise ValueError("invalid JSON-RPC message")
        return message

    def close(self):
        self.closed = True
        if self.socket:
            try:
                self.socket.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            self.socket.close()
            self.reader.close()
        while True:
            try:
                item = self._outbox.get_nowait()
                item["error"] = ConnectionError("HUB connection closed")
                item["event"].set()
            except queue.Empty:
                break


class InvocationContext:
    """能力处理器的进度、日志和协作式取消；绑定原始连接。"""

    def __init__(self, client, invocation_id, cancellation, connection=None):
        self.client, self.invocation_id, self._cancellation = client, invocation_id, cancellation
        self._connection = connection

    def _notify(self, method, params):
        if self._connection:
            self._connection.send({"jsonrpc": "2.0", "method": method, "params": params})
        else:
            self.client.notify(method, params)

    def progress(self, value, message=None):
        params = {"invocation_id": self.invocation_id, "progress": float(value)}
        if message is not None:
            params["message"] = message
        self._notify("$/progress", params)

    def log(self, level, message):
        self._notify(
            "$/log", {"invocation_id": self.invocation_id, "level": level, "message": str(message)}
        )

    def is_cancelled(self):
        return self._cancellation.is_set()

    def raise_if_cancelled(self):
        if self.is_cancelled():
            raise HubError(-32005, "调用已取消")


class HubClient:
    """线程安全客户端；重连只恢复注册/订阅，不重放业务请求。"""

    def __init__(
        self,
        endpoint=None,
        token=None,
        tool_id=None,
        max_frame_bytes=8 * 1024 * 1024,
        reconnect=False,
        reconnect_delay=0.1,
        scheduler=None,
        streams=None,
    ):
        self.endpoint, self.token, self.tool_id = endpoint, token, tool_id
        self.max_frame_bytes = max_frame_bytes
        self.reconnect, self.reconnect_delay = reconnect, reconnect_delay
        self.scheduler, self.streams = scheduler, streams
        self._connection = self._thread = None
        self._lock = threading.RLock()
        self._next_id = 1
        self._pending, self._handlers, self._active = {}, {}, {}
        self._progress, self._events, self._logs = {}, {}, {}
        self._executor = ThreadPoolExecutor(max_workers=8, thread_name_prefix="hub-tool")
        self._closed, self._ready = threading.Event(), threading.Event()
        self._disconnected = threading.Event()
        self._serve_once = False
        self.session_id, self.version = None, None
        self.last_error = None

    def capability(
        self, name, description="", input_schema=None, output_schema=None, streaming=False
    ):
        def decorate(function):
            self.add_capability(name, function, description=description, streaming=streaming)
            return function

        return decorate

    def add_capability(self, name, function, **metadata):
        self._handlers[name] = {
            "function": function,
            "description": metadata.get("description", ""),
            "streaming": metadata.get("streaming", False),
        }

    def _endpoint(self):
        endpoint = self.endpoint or os.environ.get("HUB_ENDPOINT")
        token = self.token or os.environ.get("HUB_TOKEN")
        self.tool_id = self.tool_id or os.environ.get("HUB_TOOL_ID")
        if not self.tool_id:
            raise ValueError("HUB_TOOL_ID is required")
        if endpoint == "stdio" or self.streams:
            return None, token
        if not endpoint:
            hub_home = os.environ.get("HUB_HOME")
            if not hub_home:
                raise ValueError("HUB_ENDPOINT or HUB_HOME is required")
            endpoint = str(Path(hub_home) / "run" / "endpoint.json")
        if endpoint.endswith(".json") or os.path.isfile(endpoint):
            with open(endpoint, encoding="utf-8") as stream:
                info = json.load(stream)
            # 每次重连重新读取文件；显式 token 优先，否则使用新文件中的 token。
            return (info.get("host", "127.0.0.1"), int(info["port"])), self.token or info["token"]
        host, port = endpoint.rsplit(":", 1)
        return (host.strip("[]"), int(port)), token

    def _open(self, timeout):
        deadline = time.monotonic() + timeout
        address, token = self._endpoint()
        if not token:
            raise ValueError("HUB_TOKEN is required")
        if address:
            sock = socket.create_connection(address, timeout)
            sock.settimeout(timeout)
            connection = _Connection(sock.makefile("rb"), None, self.max_frame_bytes, sock)
        else:
            reader, writer = self.streams or (sys.stdin.buffer, sys.stdout.buffer)
            connection = _Connection(reader, writer, self.max_frame_bytes)
        with self._lock:
            if self._closed.is_set():
                connection.close()
                raise ConnectionError("HUB client closed")
            self._connection = connection
        try:
            deferred = []
            hello = self._exchange(
                connection,
                "hub.hello",
                HelloParams(
                    token=token,
                    tool_id=self.tool_id,
                    version=ProtocolVersion(major=1, minor=0),
                ).to_wire(),
                deferred,
                deadline,
            )
            if not hello.get("session_id") or hello.get("version", {}).get("major") != 1:
                raise HubError(-32009, "无效或不兼容的 HUB 握手")
            self.session_id, self.version = hello["session_id"], hello["version"]
            self._exchange(
                connection,
                "hub.register",
                {
                    "provides": [
                        {
                            "name": key,
                            "description": value["description"],
                            "streaming": value["streaming"],
                        }
                        for key, value in self._handlers.items()
                    ]
                },
                deferred,
                deadline,
            )
            for topic in list(self._events):
                self._exchange(
                    connection, "hub.event.subscribe", {"topic": topic}, deferred, deadline
                )
            if connection.socket:
                connection.socket.settimeout(None)
            with self._lock:
                if self._closed.is_set():
                    raise ConnectionError("HUB client closed during registration")
                self._ready.set()
            for message in deferred:
                self._handle(message, connection)
            return connection
        except Exception:
            connection.close()
            raise

    def _exchange(self, connection, method, params, deferred, deadline):
        request_id = self._allocate_id()
        connection.send(
            {"jsonrpc": "2.0", "method": method, "params": params, "id": request_id},
            timeout=max(0.001, deadline - time.monotonic()),
        )
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise HubError(-32004, "HUB 握手或注册超时")
            if connection.socket:
                connection.socket.settimeout(remaining)
            message = connection.read()
            if "method" in message:
                if len(deferred) >= 1024:
                    raise ValueError("too many messages during registration")
                deferred.append(message)
                continue
            if message.get("id") != request_id:
                raise ValueError("unexpected JSON-RPC response id")
            if "error" in message:
                error = message["error"]
                raise HubError(error["code"], error["message"], error.get("data"))
            return message["result"]

    def _allocate_id(self):
        with self._lock:
            value = self._next_id
            self._next_id += 1
            return value

    def connect(self, timeout=10, once=False):
        self._serve_once = once
        if self._thread is not None or self._closed.is_set():
            raise RuntimeError("connect() may only be called once")
        # 握手也在线程内执行，stdio 无响应时调用方仍有明确超时。
        initial, result = threading.Event(), {}

        def run():
            try:
                connection = self._open(timeout)
            except Exception as error:
                result["error"] = error
                initial.set()
                self._disconnected.set()
                return
            initial.set()
            self._read_loop(connection, timeout)

        self._thread = threading.Thread(target=run, daemon=True, name="hub-sdk-reader")
        self._thread.start()
        if not initial.wait(timeout):
            self.close()
            raise HubError(-32004, "HUB 握手超时")
        if "error" in result:
            self.close()
            raise result["error"]
        return self

    def wait_connected(self, timeout=10):
        return self._ready.wait(timeout)

    def request(self, method, params=None, timeout=30, progress=None, cancellation=None, log=None):
        if not self._ready.is_set() or self._closed.is_set():
            raise ConnectionError("HUB connection is not ready")
        request_id = self._allocate_id()
        item = {"event": threading.Event(), "result": None, "error": None}
        with self._lock:
            if not self._ready.is_set() or self._closed.is_set():
                raise ConnectionError("HUB connection is not ready")
            connection = self._connection
            self._pending[request_id] = item
            self._progress[str(request_id)], self._logs[str(request_id)] = progress, log
        deadline = None if timeout is None else time.monotonic() + timeout
        try:
            connection.send(
                {"jsonrpc": "2.0", "method": method, "params": params or {}, "id": request_id},
                timeout=10 if timeout is None else min(10, max(0.001, timeout)),
                cancellation=cancellation,
            )
            while not item["event"].wait(0.01):
                cancelled = cancellation is not None and cancellation.is_set()
                if cancelled or (deadline is not None and time.monotonic() >= deadline):
                    if method == "hub.invoke":
                        try:
                            connection.send(
                                {
                                    "jsonrpc": "2.0",
                                    "method": "hub.cancel",
                                    "params": {"invocation_id": str(request_id)},
                                },
                                timeout=0.1,
                            )
                        except (OSError, HubError):
                            pass
                    raise HubError(
                        -32005 if cancelled else -32004, "调用已取消" if cancelled else "调用超时"
                    )
            if item["error"]:
                error = item["error"]
                raise HubError(error["code"], error["message"], error.get("data"))
            return item["result"]
        finally:
            with self._lock:
                self._pending.pop(request_id, None)
                self._progress.pop(str(request_id), None)
                self._logs.pop(str(request_id), None)

    def call(self, capability, payload, timeout=30, progress=None, cancellation=None, log=None):
        params = {"capability": capability, "input": payload}
        if timeout is not None:
            params["timeout_ms"] = max(1, int(timeout * 1000))
        result = self.request("hub.invoke", params, timeout, progress, cancellation, log)
        return result.get("output", result) if isinstance(result, dict) else result

    def notify(self, method, params=None):
        if not self._ready.is_set():
            raise ConnectionError("HUB connection is not ready")
        self._connection.send({"jsonrpc": "2.0", "method": method, "params": params or {}})

    def publish_event(self, topic, data):
        return self.request("hub.event.publish", {"topic": topic, "data": data})

    def subscribe_event(self, topic, callback):
        def subscriber(data):
            callback(data)

        with self._lock:
            self._events.setdefault(topic, []).append(subscriber)
        try:
            return self.request("hub.event.subscribe", {"topic": topic})
        except Exception:
            with self._lock:
                callbacks = self._events.get(topic, [])
                if subscriber in callbacks:
                    callbacks.remove(subscriber)
                if not callbacks:
                    self._events.pop(topic, None)
            raise

    def data_get(self, key):
        return self.request("hub.data.get", {"key": key})

    def data_set(self, key, value):
        return self.request("hub.data.set", {"key": key, "value": value})

    def data_query(self, query):
        return self.request("hub.data.query", {"query": query})

    def _fail_pending(self, message):
        with self._lock:
            for item in self._pending.values():
                item["error"] = {"code": -32008, "message": message}
                item["event"].set()
            self._pending.clear()
            self._progress.clear()
            self._logs.clear()
            for event in self._active.values():
                event.set()
            self._active.clear()

    def _read_loop(self, connection, timeout):
        while not self._closed.is_set():
            try:
                while not self._closed.is_set():
                    message = connection.read()
                    if "method" in message:
                        self._handle(message, connection)
                    else:
                        with self._lock:
                            item = self._pending.get(message.get("id"))
                        if item:
                            item["result"], item["error"] = (
                                message.get("result"),
                                message.get("error"),
                            )
                            item["event"].set()
            except (OSError, ValueError, RuntimeError) as error:
                self.last_error = error
            finally:
                self._ready.clear()
                self._fail_pending("HUB connection closed")
                connection.close()
            if not self.reconnect or self.streams or self._endpoint_is_stdio():
                break
            while not self._closed.wait(self.reconnect_delay):
                try:
                    connection = self._open(timeout)
                    break
                except (OSError, ValueError, HubError) as error:
                    self.last_error = error
        self._disconnected.set()

    def _endpoint_is_stdio(self):
        return (self.endpoint or os.environ.get("HUB_ENDPOINT")) == "stdio"

    def _handle(self, message, connection):
        if self._closed.is_set():
            return
        method, params, request_id = (
            message["method"],
            message.get("params") or {},
            message.get("id"),
        )
        if method in ("$/progress", "$/log"):
            mapping = self._progress if method == "$/progress" else self._logs
            callback = mapping.get(str(params.get("invocation_id")))
            if callback:
                args = (
                    (params.get("progress", 0), params.get("message"))
                    if method == "$/progress"
                    else (params,)
                )
                self._executor.submit(callback, *args)
        elif method == "$/event":
            for topic, callbacks in list(self._events.items()):
                if topic in ("*", params.get("topic")) or (
                    topic.endswith(".*") and params.get("topic", "").startswith(topic[:-1])
                ):
                    for callback in callbacks:
                        self._executor.submit(callback, params.get("data"))
        elif method == "tool.cancel":
            with self._lock:
                event = self._active.get(str(params.get("invocation_id")))
            if event:
                event.set()
        elif method == "tool.invoke" and request_id is not None:
            cancellation = threading.Event()
            key = str(params.get("invocation_id", request_id))
            with self._lock:
                self._active[key] = cancellation
            self._executor.submit(self._invoke, request_id, params, connection, cancellation)
        elif method == "tool.shutdown":
            self.close()
        elif request_id is not None:
            connection.send(
                {
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "error": {"code": -32601, "message": "Method not found"},
                }
            )

    def _invoke(self, request_id, params, connection, cancellation):
        invocation_id = str(params.get("invocation_id", request_id))
        full_name = params.get("capability", "")
        prefix = self.tool_id + "."
        local_name = full_name[len(prefix) :] if full_name.startswith(prefix) else full_name
        handler = self._handlers.get(local_name) or self._handlers.get(full_name)
        context = InvocationContext(self, invocation_id, cancellation, connection)
        response = {"jsonrpc": "2.0", "id": request_id}
        try:
            if not handler:
                raise HubError(-32002, "Capability not found")
            context.raise_if_cancelled()
            if self.scheduler:

                def scheduled():
                    context.raise_if_cancelled()
                    return handler["function"](params.get("input"), context)

                event, result = self.scheduler.submit(scheduled)
                while not event.wait(0.01):
                    context.raise_if_cancelled()
                if "error" in result:
                    raise result["error"]
                output = result["value"]
            else:
                output = handler["function"](params.get("input"), context)
            context.raise_if_cancelled()
            response["result"] = {"output": output}
        except HubError as error:
            response["error"] = {"code": error.code, "message": str(error), "data": error.data}
        except Exception as error:
            response["error"] = {"code": -32603, "message": str(error)}
        try:
            connection.send(response)
        except (OSError, ValueError):
            pass
        finally:
            with self._lock:
                if self._active.get(invocation_id) is cancellation:
                    self._active.pop(invocation_id, None)
            if self._serve_once:
                self.close()

    async def call_async(self, capability, payload, timeout=30, progress=None):
        cancellation = threading.Event()
        loop = asyncio.get_event_loop()
        future = loop.run_in_executor(
            None, lambda: self.call(capability, payload, timeout, progress, cancellation)
        )
        try:
            return await future
        except asyncio.CancelledError:
            cancellation.set()
            raise

    def close(self):
        self._closed.set()
        with self._lock:
            self._ready.clear()
            connection = self._connection
        self._fail_pending("HUB client closed")
        if connection:
            connection.close()
        self._disconnected.set()
        self._executor.shutdown(wait=False)

    def serve_forever(self, once=False):
        self._serve_once = self._serve_once or once
        self._disconnected.wait()


class MainThreadScheduler:
    """创建线程负责 drain；其他线程只能投递任务。"""

    def __init__(self):
        self._queue, self._lock = [], threading.Lock()
        self.thread_id = threading.get_ident()

    def submit(self, function, *args, **kwargs):
        event, result = threading.Event(), {}
        with self._lock:
            self._queue.append((function, args, kwargs, event, result))
        return event, result

    def drain(self, limit=None):
        if threading.get_ident() != self.thread_id:
            raise RuntimeError("drain() must run on the scheduler owner thread")
        count = 0
        while limit is None or count < limit:
            with self._lock:
                if not self._queue:
                    break
                function, args, kwargs, event, result = self._queue.pop(0)
            try:
                result["value"] = function(*args, **kwargs)
            except Exception as error:
                result["error"] = error
            finally:
                event.set()
            count += 1
        return count


__all__ = ["HubClient", "HubError", "InvocationContext", "MainThreadScheduler", "__version__"]
