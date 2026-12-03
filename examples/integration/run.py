"""真实hubd三语言三角与重启；仅创建target隔离目录/持有的子进程。"""
import contextlib
import hashlib
import json
import os
import queue
import shutil
import socket
import subprocess
import sys
import time
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TARGET = (ROOT / "target").resolve()
sys.path.insert(0, str(ROOT / "sdks/python/src"))
from hub_sdk import HubClient, HubError  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
sys.stderr.reconfigure(encoding="utf-8")
SUFFIX = ".exe" if os.name == "nt" else ""
BUILD = Path(os.environ.get("CARGO_TARGET_DIR", TARGET / "c04-target")).resolve()
assert BUILD.is_relative_to(TARGET), BUILD
BIN = BUILD / "debug"
NODE = os.environ.get("HUB_C12_NODE", "node")
PYTHON = getattr(sys, "_base_executable", sys.executable)
PORTABLE_NODE = TARGET / "06-runtime-node2214/node-v22.14.0-win-x64/node.exe"
if PORTABLE_NODE.is_file():
    NODE = str(PORTABLE_NODE)
LANGUAGES = ("python", "rust", "typescript")
NEXT = dict(zip(LANGUAGES, ("rust", "typescript", "python")))


def wait(check, description, timeout=15):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            result = check()
            if result:
                return result
        except (HubError, ConnectionError, OSError, json.JSONDecodeError):
            pass
        time.sleep(0.025)  # 等待可观察的RPC状态，不猜测进程启动时间。
    raise AssertionError("observable handshake timeout: " + description)


class Scenario:
    def __init__(self):
        self.root = TARGET / "test-tmp" / ("06-c12-" + uuid.uuid4().hex)
        self.home = self.root / "home"
        self.home.mkdir(parents=True)
        self.children = []
        self.peers = {}
        self.daemon = self.control = None
        self.cancellations = queue.Queue()
        print("FIXTURE " + str(self.root), flush=True)

    def environment(self):
        assert self.home.resolve().is_relative_to(TARGET)
        result = dict(
            os.environ,
            HUB_HOME=str(self.home),
            TMP=str(TARGET / "test-tmp"),
            TEMP=str(TARGET / "test-tmp"),
        )
        for key in ("HUB_TOKEN", "HUB_ENDPOINT", "HUB_TEST_STAGE", "HUB_SOURCE"):
            result.pop(key, None)
        return result

    def spawn(self, args, label, extra=None):
        environment = self.environment()  # 每次spawn前解析、验证隔离根。
        environment.update(extra or {})
        with (self.root / (label + ".log")).open("wb") as log:
            child = subprocess.Popen(
                list(map(str, args)),
                cwd=str(ROOT),
                env=environment,
                stdin=subprocess.DEVNULL,
                stdout=log,
                stderr=log,
            )
        self.children.append(child)
        print("SPAWN_OWNED " + label + " pid=" + str(child.pid), flush=True)
        return child

    def cli(self, *args):
        environment = self.environment()
        result = subprocess.run(
            [str(BIN / ("hub" + SUFFIX)), *map(str, args)],
            env=environment,
            capture_output=True,
            timeout=20,
        )
        assert result.returncode == 0, result.stderr.decode("utf-8", "replace")
        return json.loads(result.stdout)

    def packages(self):
        for language in LANGUAGES:
            package = self.root / language
            package.mkdir()
            if language == "python":
                entry = "main.py"
                shutil.copyfile(
                    ROOT / "examples/integration/python_peer.py", package / entry
                )
                args = [
                    PYTHON,
                    "-I",
                    "-B",
                    "-c",
                    "import runpy,sys;sys.path.insert(0,"
                    + repr(str(ROOT / "sdks/python/src"))
                    + " );runpy.run_path("
                    + repr(str(package / entry))
                    + ",run_name='__main__')",
                ]
                kind = "python"
            elif language == "rust":
                entry = "peer" + SUFFIX
                shutil.copyfile(
                    BIN / "examples" / ("c12_peer" + SUFFIX), package / entry
                )
                args, kind = [package / entry], "exe"
            else:
                entry = "main.ts"
                source = (ROOT / "examples/integration/typescript_peer.ts").read_text(
                    encoding="utf-8"
                )
                source = source.replace(
                    "../../sdks/typescript/src/index.ts",
                    (ROOT / "sdks/typescript/src/index.ts").as_uri(),
                )
                (package / entry).write_text(source, encoding="utf-8")
                (package / "package.json").write_text('{"type":"module"}')
                args, kind = (
                    [NODE, "--experimental-strip-types", package / entry],
                    "node",
                )
            (package / "schema.json").write_text('{"type":"object"}')
            manifest = (
                '[tool]\nid="com.example.c12-'
                + language
                + '"\nname="C12 '
                + language
                + '"\nversion="1.0.0"\n[runtime]\nkind="'
                + kind
                + '"\nentry="'
                + entry
                + '"\nmode="attached"\npython=">=3.7,<4"\n'
                '[events]\npublishes=["c12.relay","c12.cancelled"]\n'
                'subscribes=["c12.relay"]\n'
            )
            for name in ("echo", "exercise", "state", "emit"):
                manifest += (
                    '[[provides]]\nname="' + name + '"\n'
                    'description="C12 SDK integration"\n'
                    'input="schema.json"\noutput="schema.json"\nstreaming=true\n'
                )
            manifest += (
                '[[requires]]\ncapability="com.example.c12-'
                + NEXT[language]
                + '.echo"\nversion="*"\n'
            )
            (package / "hub.tool.toml").write_text(manifest, encoding="utf-8")
            self.cli("dev", "validate", package, "--json")
            self.cli("dev", "link", package, "--json")
            self.peers[language] = args
        control = self.root / "control"
        control.mkdir()
        (control / "entry.py").write_text(
            "# 连接由examples/integration/run.py持有。\n", encoding="utf-8"
        )
        manifest = (
            '[tool]\nid="com.example.c12-control"\nname="C12 control"\n'
            'version="1.0.0"\n[runtime]\nkind="python"\nentry="entry.py"\n'
            'mode="attached"\npython=">=3.7,<4"\n'
            '[events]\nsubscribes=["c12.cancelled"]\n'
        )
        for language in LANGUAGES:
            for name in ("echo", "exercise", "state", "emit"):
                manifest += (
                    '[[requires]]\ncapability="com.example.c12-'
                    + language
                    + "."
                    + name
                    + '"\nversion="*"\n'
                )
        (control / "hub.tool.toml").write_text(manifest, encoding="utf-8")
        self.cli("dev", "link", control, "--json")

    def start_daemon(self, generation):
        self.daemon = self.spawn([BIN / ("hubd" + SUFFIX)], "hubd-" + str(generation))

        def endpoint():
            assert self.daemon.poll() is None, "owned daemon exited"
            path = self.home / "run/endpoint.json"
            if path.is_file():
                value = json.loads(path.read_text())
                if value["process_id"] == self.daemon.pid:
                    return value
            return None

        return wait(endpoint, "daemon endpoint PID")

    def call(self, language, capability, payload):
        return self.control.call(
            "com.example.c12-" + language + "." + capability, payload, timeout=8
        )

    def ready(self):
        result = {}
        for language in LANGUAGES:
            result[language] = wait(
                lambda: self.call(language, "state", {}), language + " registered"
            )
        return result

    def phase(self, generation):
        cancellations = self.cancellations
        for language in LANGUAGES:
            for case, expected in (
                ("success", 0),
                ("error", -32602),
                ("timeout", -32004),
                ("cancel", -32005),
            ):
                probe = uuid.uuid4().hex
                result = self.call(language, "exercise", {"case": case, "probe": probe})
                assert result["code"] == expected, result
                assert result["caller"] == language, result
                assert result["progress"] == (2 if case == "success" else 1), result
                if case == "cancel":
                    # 首个progress立即触发取消；并行到达的日志允许被取消清退。
                    assert result["logs"] in (0, 1), result
                else:
                    assert result["logs"] == 1, result
                if case == "success":
                    assert result["output"] == {
                        "origin": NEXT[language],
                        "probe": probe,
                    }, result
                elif case == "error":
                    assert result["data"] == {"origin": NEXT[language]}, result
                else:
                    deadline = time.monotonic() + 5
                    while True:
                        event = cancellations.get(
                            timeout=max(0.1, deadline - time.monotonic())
                        )
                        if event.get("probe") == probe:
                            assert event["origin"] == NEXT[language], event
                            break
                        assert time.monotonic() < deadline, event
                print(
                    "EDGE "
                    + language
                    + " -> "
                    + NEXT[language]
                    + " "
                    + case
                    + " code="
                    + str(expected)
                    + " progress="
                    + str(result["progress"])
                    + " logs="
                    + str(result["logs"])
                    + " generation="
                    + str(generation),
                    flush=True,
                )
        event = {"generation": generation, "probe": uuid.uuid4().hex}
        self.call("rust", "emit", event)
        for language in LANGUAGES:
            wait(
                lambda: self.call(language, "state", {})["event"] == event,
                language + " restored event subscription",
            )
        print("EVENT_ALL_THREE generation=" + str(generation), flush=True)

    def run(self):
        self.packages()
        endpoint = self.start_daemon(1)
        self.control = HubClient(
            endpoint=str(self.home / "run/endpoint.json"),
            tool_id="com.example.c12-control",
            reconnect=True,
        )
        self.control.connect()
        # 只订阅一次，后续daemon重启由SDK恢复。
        self.control.subscribe_event("c12.cancelled", self.cancellations.put)
        for language, args in self.peers.items():
            self.peers[language] = self.spawn(
                args, language, {"HUB_TOOL_ID": "com.example.c12-" + language}
            )
        before = self.ready()
        self.phase(1)
        self.cli("stop", "--json")
        self.daemon.wait(timeout=20)
        assert self.daemon.returncode == 0
        updated = self.start_daemon(2)
        assert endpoint["token"] != updated["token"]
        # 真正把第一代token发到第二代监听端口，不以字符串变化代替鉴权负例。
        hello = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "hub.hello",
            "params": {
                "token": endpoint["token"],
                "tool_id": "com.hub.cli",
                "version": {"major": 1, "minor": 0},
            },
        }
        assert updated["host"] in ("127.0.0.1", "::1", "localhost")
        address = (updated["host"], updated["port"])
        with socket.create_connection(address, timeout=3) as connection:
            connection.sendall(json.dumps(hello).encode("utf-8") + b"\n")
            with connection.makefile("rb") as reader:
                response = json.loads(reader.readline(65537))
            assert response.get("id") == 1, "旧token握手响应ID不匹配"
            assert response.get("jsonrpc") == "2.0", "旧token握手响应协议无效"
            assert (
                response.get("error", {}).get("code") == -32003
            ), "旧token未被新endpoint以PermissionDenied拒绝"
        print("OLD_TOKEN_REJECTED_NEW_ENDPOINT code=-32003 generation=2", flush=True)
        self.control.wait_connected(15)
        after = self.ready()
        for language in LANGUAGES:
            assert self.peers[language].poll() is None
            assert (
                before[language]["pid"]
                == after[language]["pid"]
                == self.peers[language].pid
            ), (language, before[language], after[language], self.peers[language].pid)
            assert before[language]["session"] != after[language]["session"]
            print("RECONNECTED_SAME_PID_NEW_SESSION " + language, flush=True)
        self.phase(2)
        self.cli("stop", "--json")
        self.daemon.wait(timeout=20)
        assert self.daemon.returncode == 0
        print(
            "PASS: real hubd triangle, progress/error/timeout/cancel, "
            "subscription/registration recovery"
        )

    def close(self):
        if self.control:
            self.control.close()
        for child in reversed(self.children):
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait(timeout=5)
        print("OWNED_CHILDREN_REAPED " + str(len(self.children)), flush=True)
        for relative in ("python_peer.py", "typescript_peer.ts", "run.py"):
            path = ROOT / "examples/integration" / relative
            print(
                "SHA256 "
                + relative
                + " "
                + hashlib.sha256(path.read_bytes()).hexdigest()
            )


if __name__ == "__main__":
    with contextlib.closing(Scenario()) as scenario:
        scenario.run()
