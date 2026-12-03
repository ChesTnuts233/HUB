"""C09：真实生产配置、在线管理、JSON 命令与独立生成产物验收。

所有进程/临时文件均在 target；通过持有的 Child 或本次隔离 daemon 的管理 API 回收。
"""
import contextlib
import hashlib
import json
import os
import socket
import subprocess
import sys
import time
import unittest
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.stdout.reconfigure(encoding="utf-8", errors="backslashreplace")
sys.stderr.reconfigure(encoding="utf-8", errors="backslashreplace")
sys.path.insert(0, str(ROOT / "crates/hub-cli/tests"))
import c04c05_e2e as base  # noqa: E402

NODE = ROOT / "target/06-runtime-node2214/node-v22.14.0-win-x64/node.exe"


def fresh():
    root = base.TARGET / "test-tmp" / ("05-c09-" + uuid.uuid4().hex)
    home = root / "home"
    home.mkdir(parents=True)
    print("FIXTURE " + str(root), flush=True)
    return root, home


def env(home, extra=None):
    result = base.environment(home)
    result["HUB_PYTHON"] = sys.executable
    if NODE.exists():
        result["PATH"] = str(NODE.parent) + os.pathsep + result["PATH"]
        result["HUB_NODE"] = str(NODE)
    if extra:
        result.update(extra)
    return result


def run(home, args, cwd=ROOT, expected=0, extra=None):
    # 每次 spawn 之前重新解析 HUB_HOME；cwd 也只能是项目目录。
    environment = env(home, extra)
    cwd = Path(cwd).resolve()
    assert cwd.is_relative_to(ROOT)
    stdout_path = home / ("cli-" + uuid.uuid4().hex + ".stdout")
    stderr_path = stdout_path.with_suffix(".stderr")
    with stdout_path.open("wb") as stdout, stderr_path.open("wb") as stderr:
        child = subprocess.Popen(
            [str(base.BIN / ("hub" + base.SUFFIX))] + list(map(str, args)),
            cwd=str(cwd),
            env=environment,
            stdin=subprocess.DEVNULL,
            stdout=stdout,
            stderr=stderr,
        )
        try:
            child.wait(timeout=35)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=5)
            raise AssertionError(
                "owned CLI timed out: "
                + repr(args)
                + " stderr="
                + stderr_path.read_text(encoding="utf-8", errors="replace")
            )
    output = stdout_path.read_bytes()
    error = stderr_path.read_bytes()
    assert child.returncode == expected, (
        args,
        child.returncode,
        error.decode("utf-8", "replace"),
    )
    if "--json" in args:
        if expected:
            assert output == b"", output
            value = json.loads(error.splitlines()[-1])
            assert value["exit_code"] == expected
        else:
            value = json.loads(output)
    else:
        value = output
    return value, error


def poll(check, seconds=12):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = check()
        if result:
            return result
        time.sleep(0.025)  # 等待可观察状态，而非猜测启动/退出时机。
    raise AssertionError("observable state handshake timed out")


class Rpc:
    def __init__(self, home, tool="com.hub.cli", token=None):
        info = json.loads((home / "run/endpoint.json").read_text())
        self.socket = socket.create_connection((info["host"], info["port"]), timeout=5)
        self.reader = self.socket.makefile("rb")
        self.next_id = 0
        self.hello = self.call(
            "hub.hello",
            {
                "token": token or info["token"],
                "tool_id": tool,
                "version": {"major": 1, "minor": 0},
            },
        )

    def call(self, method, params, notification=False):
        self.next_id += 1
        request = {"jsonrpc": "2.0", "method": method, "params": params}
        if not notification:
            request["id"] = self.next_id
        self.socket.sendall(json.dumps(request).encode() + b"\n")
        if notification:
            return None
        while True:
            line = self.reader.readline()
            assert line, "RPC closed before response"
            result = json.loads(line)
            if result.get("id") == self.next_id:
                return result

    def close(self):
        self.reader.close()
        self.socket.close()

    def __enter__(self):
        return self

    def __exit__(self, *unused):
        self.close()


class Production(unittest.TestCase):
    def start(self, home, extra=None):
        log_path = home / ("daemon-" + uuid.uuid4().hex + ".log")
        with log_path.open("wb") as log:
            child = subprocess.Popen(
                [str(base.BIN / ("hubd" + base.SUFFIX))],
                cwd=str(ROOT),
                env=env(home, extra),
                stdin=subprocess.DEVNULL,
                stdout=log,
                stderr=log,
            )
        self.addCleanup(self.stop, home, child)

        def ready():
            if child.poll() is not None:
                self.fail(log_path.read_text(encoding="utf-8", errors="replace"))
            return (home / "run/endpoint.json").is_file()

        poll(ready)
        return child

    def stop(self, home, child):
        if child.poll() is None:
            try:
                run(home, ["stop", "--json"])
                child.wait(timeout=15)
            finally:
                if child.poll() is None:
                    child.kill()
                    child.wait(timeout=5)
        self.assertEqual(child.returncode, 0)

    def init_tool(self, root, home, runtime="python", mode="daemon", name="tool"):
        path = root / name
        run(
            home, ["init", "tool", "--runtime", runtime, "--mode", mode, path, "--json"]
        )
        run(home, ["dev", "validate", path, "--json"])
        run(home, ["dev", "link", path, "--json"])
        return path, "com.example." + name.replace("_", "-")

    def plugin(
        self,
        root,
        home,
        name,
        extension="middleware",
        dependency=None,
        crash=False,
        bad=False,
    ):
        path = root / name
        run(home, ["init", "plugin", "--extension", extension, path, "--json"])
        manifest = path / "hub.plugin.toml"
        text = manifest.read_text().replace("com.example.plugin", "com.example." + name)
        if dependency:
            text = text.replace(
                "[plugin]", '[plugin]\ndependencies=["' + dependency + '"]'
            )
        manifest.write_text(text)
        entry = path / "main.py"
        source = entry.read_text(encoding="utf-8")
        source = source.replace(
            'return {"allow": True}',
            'return {"allow": not payload.get("input", {}).get("deny", False)}',
        )
        source = "from pathlib import Path\n" + source
        if extension == "gateway":
            source = source.replace(
                'if extension == "source":',
                'if extension == "gateway" and operation == "serve.start":\n'
                '        with open("gateway-starts.jsonl", "a") as stream:\n'
                '            stream.write(str(os.getpid()) + "\\n")\n'
                '    if extension == "source":',
            )
        marker = path / "starts.jsonl"
        source = source.replace(
            'if method == "plugin.lifecycle":',
            'if method == "plugin.lifecycle":\n'
            '        if request.get("params", {}).get("action") == "start":\n'
            "            with open(" + repr(str(marker)) + ', "a") as stream:\n'
            '                stream.write(str(os.getpid()) + "\\n")',
        )
        if crash:
            source = source.replace(
                'if request.get("params", {}).get("action") == "stop":',
                'if request.get("params", {}).get("action") == "start" '
                'and not Path("crashed-once").exists():\n'
                '            Path("crashed-once").write_text('
                '"owned crash after start acknowledgement")\n'
                "            raise SystemExit(0)\n"
                '        if request.get("params", {}).get("action") == "stop":',
            )
        if bad:
            source = "raise SystemExit(1)\n"
        entry.write_text(source, encoding="utf-8")
        run(home, ["dev", "link", path, "--json"])
        return path, "com.example." + name

    def states(self, home):
        data, _ = run(home, ["status", "--json"])
        return {record["id"]: record for record in data["plugins"]}

    def test_clean_python_init_validate_link_auto_call_and_json_errors(self):
        root, home = fresh()
        _, tool = self.init_tool(root, home, mode="oneshot", name="clean")
        # 不修改任何生成文件，实际 uv Python -> hubd -> CLI 调用。
        try:
            result, error = run(
                home, ["call", tool + ".ping", "--input", '{"hello":"world"}', "--json"]
            )
            self.assertEqual(result, {"pong": True, "input": {"hello": "world"}})
            self.assertNotIn(b"hubd", error)
            run(home, ["start", "--json"])
            run(home, ["list", "--json"])
            run(home, ["describe", tool + ".ping", "--json"])
            run(
                home,
                [
                    "codegen",
                    "client",
                    tool,
                    "--lang",
                    "ts",
                    "--output",
                    root / "remote-client",
                    "--json",
                ],
            )
            run(home, ["dev", "call", tool + ".ping", "--json"])
            run(home, ["logs", tool, "--json"])
            run(home, ["call", tool + ".ping", "--input", "{bad", "--json"], expected=2)
            run(home, ["call", "missing.ping", "--json"], expected=112)
            run(home, ["--json", "init", "tool"], expected=2)
            run(home, ["login", "future", "--json"], expected=1)
        finally:
            if (home / "run/endpoint.json").exists():
                run(home, ["stop", "--json"])

    def test_online_disable_unregister_dependency_failure_crash_and_restart(self):
        root, home = fresh()
        _, tool = self.init_tool(root, home, runtime="node")
        plugin, plugin_id = self.plugin(root, home, "guard")
        daemon = self.start(home)
        run(
            home,
            ["call", tool + ".ping", "--input", '{"deny":true}', "--json"],
            expected=112,
        )
        state, _ = run(home, ["plugin", "disable", plugin_id, "--json"])
        self.assertEqual(state["runtime_state"], "disabled")
        self.assertFalse(state["desired_enabled"])
        run(home, ["call", tool + ".ping", "--input", '{"deny":true}', "--json"])
        starts = (plugin / "starts.jsonl").read_text()
        for _ in range(10):
            self.assertEqual(self.states(home)[plugin_id]["runtime_state"], "disabled")
        self.assertEqual((plugin / "starts.jsonl").read_text(), starts)
        run(home, ["plugin", "enable", plugin_id, "--json"])
        run(
            home,
            ["call", tool + ".ping", "--input", '{"deny":true}', "--json"],
            expected=112,
        )
        _, dependent = self.plugin(root, home, "dependent", dependency=plugin_id)
        poll(
            lambda: self.states(home).get(dependent, {}).get("runtime_state")
            == "running"
        )
        run(home, ["plugin", "disable", plugin_id, "--json"], expected=103)
        self.assertTrue(self.states(home)[plugin_id]["desired_enabled"])
        run(home, ["plugin", "disable", dependent, "--json"])
        run(home, ["plugin", "disable", plugin_id, "--json"])
        crashing, crash_id = self.plugin(
            root, home, "crasher", extension="gateway", crash=True
        )
        poll(
            lambda: (crashing / "starts.jsonl").exists()
            and len((crashing / "starts.jsonl").read_text().splitlines()) >= 2
        )
        poll(
            lambda: self.states(home).get(crash_id, {}).get("runtime_state")
            == "running"
        )
        poll(
            lambda: (crashing / "gateway-starts.jsonl").exists()
            and (crashing / "starts.jsonl").read_text().splitlines()[-1]
            in (crashing / "gateway-starts.jsonl").read_text().splitlines()
        )
        _, failed_id = self.plugin(root, home, "broken", bad=True)
        state = poll(
            lambda: (lambda value: value if value and value.get("error") else None)(
                self.states(home).get(failed_id)
            )
        )
        self.assertEqual(state["runtime_state"], "failed")
        self.assertTrue(state["error"])
        run(home, ["plugin", "disable", failed_id, "--json"])
        run(home, ["plugin", "enable", failed_id, "--json"], expected=115)
        self.assertTrue(self.states(home)[failed_id]["desired_enabled"])
        run(home, ["plugin", "disable", failed_id, "--json"])
        run(home, ["plugin", "disable", crash_id, "--json"])
        # 关闭本轮持有的 daemon，重启后 desired=false 不会被 supervisor 拉起。
        self.stop(home, daemon)
        self.start(home)
        states = self.states(home)
        self.assertTrue(
            all(value["runtime_state"] == "disabled" for value in states.values())
        )
        with contextlib.closing(
            __import__("sqlite3").connect(home / "data/hub.sqlite3")
        ) as db:
            self.assertEqual(
                db.execute("SELECT SUM(enabled) FROM plugin_state").fetchone(), (0,)
            )

    def test_config_priority_defaults_errors_idle_log_filter_and_admin_authority(self):
        root, home = fresh()
        tool_path, tool = self.init_tool(root, home, runtime="node")
        plugin, plugin_id = self.plugin(root, home, "guard")
        (home / "config.toml").write_text(
            'idle_timeout_ms=2000\nlog_level="error"\n[plugins]\n"'
            + plugin_id
            + '"=false\n'
        )
        entry = tool_path / "main.js"
        source = entry.read_text()
        source = (
            'import fs from "node:fs";\n'
            'console.log("INFO_MARKER"); console.error("ERR_MARKER");\n'
            'fs.writeFileSync("issued-token", process.env.HUB_TOKEN);\n' + source
        )
        source = source.replace(
            "pong: true, input:", "pong: true, pid: process.pid, input:"
        )
        entry.write_text(source)
        self.start(home)
        status, _ = run(home, ["status", "--json"])
        self.assertEqual(status["configuration"]["idle_timeout_ms"], 2000)
        self.assertEqual(status["configuration"]["log_level"], "error")
        state = self.states(home)[plugin_id]
        self.assertTrue(state["desired_enabled"])
        self.assertFalse(state["effective_enabled"])
        self.assertFalse((plugin / "starts.jsonl").exists())
        run(home, ["plugin", "enable", plugin_id, "--json"], expected=103)
        first, _ = run(home, ["call", tool + ".ping", "--json"])
        log_path = home / "logs" / (tool + ".log")
        poll(lambda: log_path.exists() and "ERR_MARKER" in log_path.read_text())
        self.assertNotIn("INFO_MARKER", log_path.read_text())
        # 已认证工具令牌不能管理；不能伪装 com.hub.cli。
        token = (tool_path / "issued-token").read_text()
        with Rpc(home, tool, token) as rpc:
            self.assertIn("result", rpc.hello)
            for method in (
                "hub.admin.stop",
                "hub.admin.status",
                "hub.admin.plugin.set",
                "hub.admin.unknown",
            ):
                self.assertEqual(rpc.call(method, {})["error"]["code"], -32003)
        with Rpc(home, "com.hub.cli", token) as rpc:
            self.assertEqual(rpc.hello["error"]["code"], -32003)
        with Rpc(home) as rpc:
            rpc.call("hub.admin.stop", {}, notification=True)
            self.assertIn("result", rpc.call("hub.admin.status", {}))
            self.assertEqual(
                rpc.call("hub.admin.stop", {"unexpected": True})["error"]["code"],
                -32602,
            )
        if os.name == "nt":
            import ctypes

            kernel = ctypes.WinDLL("kernel32", use_last_error=True)
            kernel.OpenProcess.restype = ctypes.c_void_p
            handle = kernel.OpenProcess(0x100000, False, first["pid"])
            if handle:
                try:
                    kernel.WaitForSingleObject.argtypes = (
                        ctypes.c_void_p,
                        ctypes.c_uint,
                    )
                    self.assertEqual(kernel.WaitForSingleObject(handle, 5000), 0)
                finally:
                    kernel.CloseHandle.argtypes = (ctypes.c_void_p,)
                    kernel.CloseHandle(handle)
        else:

            def exited():
                try:
                    os.kill(first["pid"], 0)
                    return False
                except ProcessLookupError:
                    return True

            poll(exited)
        second, _ = run(home, ["call", tool + ".ping", "--json"])
        self.assertNotEqual(first["pid"], second["pid"])
        # 第二个 daemon 使用相同 HOME 失败且不破坏第一个 endpoint。
        duplicate = subprocess.Popen(
            [str(base.BIN / ("hubd" + base.SUFFIX))],
            env=env(home),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        try:
            duplicate.communicate(timeout=10)
        finally:
            if duplicate.poll() is None:
                duplicate.kill()
                duplicate.communicate(timeout=5)
        self.assertNotEqual(duplicate.returncode, 0)
        self.assertTrue(run(home, ["status", "--json"])[0]["running"])
        for text, field in [
            ("idle_timeot_ms=1", "idle_timeot_ms"),
            ("idle_timeout_ms=0", "idle_timeout_ms"),
            ('log_level="verbose"', "log_level"),
        ]:
            _, bad_home = fresh()
            (bad_home / "config.toml").write_text(text)
            _, error = run(bad_home, ["start", "--json"], expected=1)
            self.assertIn(field, json.loads(error)["error"])
            self.assertFalse((bad_home / "run/endpoint.json").exists())
        _, unknown_home = fresh()
        (unknown_home / "config.toml").write_text(
            '[plugins]\n"com.example.unknown"=false\n'
        )
        run(unknown_home, ["start", "--json"], expected=1)
        self.assertIn(
            "plugins.com.example.unknown",
            (unknown_home / "logs/hubd.log").read_text(encoding="utf-8"),
        )
        self.assertFalse((unknown_home / "run/endpoint.json").exists())
        _, default_home = fresh()
        self.start(default_home)
        defaults = run(default_home, ["status", "--json"])[0]["configuration"]
        self.assertEqual(
            (defaults["idle_timeout_ms"], defaults["log_level"]), (900000, "info")
        )

    def test_init_no_overwrite_plugin_operation_negative_and_json_install_lifecycle(
        self
    ):
        root, home = fresh()
        existing = root / "existing"
        existing.mkdir()
        (existing / "main.py").write_text("business = 1\n")
        run(
            home,
            [
                "init",
                "tool",
                "--runtime",
                "python",
                "--mode",
                "daemon",
                existing,
                "--json",
            ],
            expected=1,
        )
        self.assertFalse((existing / "hub.tool.toml").exists())
        self.assertEqual((existing / "main.py").read_text(), "business = 1\n")
        for extension in (
            "middleware",
            "source",
            "data-provider",
            "runtime",
            "transport",
            "gateway",
            "ui",
        ):
            path = root / extension
            run(home, ["init", "plugin", "--extension", extension, path, "--json"])
            run(home, ["dev", "plugin-test", path, "--json"])
        broken = root / "data-provider" / "main.py"
        broken.write_text(
            broken.read_text(encoding="utf-8").replace(
                'return {"value": namespace.get(key)}', 'return {"value": None}'
            ),
            encoding="utf-8",
        )
        _, error = run(
            home, ["dev", "plugin-test", broken.parent, "--json"], expected=1
        )
        self.assertIn("set-get", json.loads(error.splitlines()[-1])["error"])
        for directory, version in ((root / "v1", "1.0.0"), (root / "v2", "2.0.0")):
            base.package(directory, "com.example.lifecycle", version)
        run(home, ["install", root / "v1", "--json"])
        run(
            home,
            ["upgrade", "com.example.lifecycle", "--json"],
            extra={"HUB_SOURCE": str(root / "v2")},
        )
        self.assertEqual(
            base.sql(home, "SELECT version FROM current_tools"), [("2.0.0",)]
        )
        run(home, ["rollback", "com.example.lifecycle", "--json"])
        self.assertEqual(
            base.sql(home, "SELECT version FROM current_tools"), [("1.0.0",)]
        )
        self.assertTrue(run(home, ["list", "--json"])[0][0]["capabilities"])
        run(home, ["uninstall", "com.example.lifecycle", "--json"])
        self.assertEqual(base.sql(home, "SELECT COUNT(*) FROM current_tools"), [(0,)])
        run(home, ["store", "verify", "--json"])
        run(home, ["store", "gc", "--json"])

    def test_call_progress_log_result_and_error_keep_json_contract(self):
        root, home = fresh()
        package = root / "feedback-provider"
        package.mkdir()
        executable = "provider" + base.SUFFIX
        os.link(
            base.BIN / "examples" / ("desktop_provider" + base.SUFFIX),
            package / executable,
        )
        (package / "schema.json").write_text('{"type":"object"}')
        (package / "hub.tool.toml").write_text(
            '[tool]\nid="com.example.cli-feedback"\n'
            'name="CLI feedback"\nversion="1.0.0"\n'
            '[runtime]\nkind="exe"\nentry="' + executable + '"\nmode="daemon"\n'
            '[[provides]]\nname="run"\ninput="schema.json"\noutput="schema.json"\n'
        )
        run(home, ["dev", "validate", package, "--json"])
        run(home, ["dev", "link", package, "--json"])
        child = self.start(home)
        capability = "com.example.cli-feedback.run"
        output, error = run(
            home, ["call", capability, "--input", '{"probe":"json"}', "--json"]
        )
        self.assertEqual(output["echo"]["probe"], "json")
        notifications = [json.loads(line) for line in error.splitlines()]
        self.assertEqual(sum(n["method"] == "$/progress" for n in notifications), 2)
        self.assertEqual(sum(n["method"] == "$/log" for n in notifications), 1)
        self.assertTrue(all(n["params"]["invocation_id"] == "2" for n in notifications))
        self.assertEqual(
            next(
                n["params"]["message"] for n in notifications if n["method"] == "$/log"
            ),
            "native-live-log",
        )
        plain, plain_error = run(
            home, ["call", capability, "--input", '{"probe":"plain"}']
        )
        self.assertEqual(json.loads(plain)["echo"]["probe"], "plain")
        self.assertIn(b"[info] native-live-log", plain_error)
        # 真实提供方先发进度/日志再返回错误；stdout仍空，stderr末行仍为错误JSON。
        _, error = run(
            home,
            ["call", capability, "--input", '{"mode":"error"}', "--json"],
            expected=103,
        )
        lines = [json.loads(line) for line in error.splitlines()]
        self.assertEqual(lines[-1]["exit_code"], 103)
        self.assertEqual([n["method"] for n in lines[:-1]].count("$/progress"), 1)
        self.assertEqual([n["method"] for n in lines[:-1]].count("$/log"), 1)
        debug, error = run(home, ["dev", "call", capability, "--json"])
        self.assertEqual(debug["response"]["output"]["echo"], {})
        self.assertEqual(len([json.loads(line) for line in error.splitlines()]), 3)
        self.stop(home, child)
        print(
            "PASS real CLI progress/log/result + remote error "
            "+ human/JSON/dev call output",
            flush=True,
        )

    def test_node_oneshot_template_checks_and_runs_without_overwrite(self):
        root, home = fresh()
        path, tool = self.init_tool(
            root, home, runtime="node", mode="oneshot", name="lint-node-oneshot"
        )
        assert path.resolve().is_relative_to(base.TARGET)
        subprocess.run(
            [str(NODE), "--check", str(path / "main.js")],
            env=env(home),
            check=True,
            timeout=10,
        )
        before = hashlib.sha256((path / "main.js").read_bytes()).hexdigest()
        run(
            home,
            ["init", "tool", "--runtime", "node", "--mode", "oneshot", path, "--json"],
            expected=1,
        )
        self.assertEqual(
            hashlib.sha256((path / "main.js").read_bytes()).hexdigest(), before
        )
        child = self.start(home)
        value, _ = run(
            home,
            ["call", tool + ".ping", "--input", '{"template":"oneshot"}', "--json"],
        )
        self.assertTrue(value["pong"])
        self.assertEqual(value["input"]["template"], "oneshot")
        self.stop(home, child)
        print(
            "Node22.14 oneshot template init/validate/link/real call/no overwrite PASS",
            flush=True,
        )

    def test_auto_start_closes_json_pipes_and_schema_errors_name_field(self):
        root, home = fresh()
        path, tool = self.init_tool(root, home, runtime="node", name="pipe-node")
        child = subprocess.Popen(
            [str(base.BIN / ("hub" + base.SUFFIX)), "call", tool + ".ping", "--json"],
            env=env(home),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        try:
            output, error = child.communicate(timeout=15)
            self.assertEqual(child.returncode, 0, error)
            self.assertTrue(json.loads(output)["pong"])
        finally:
            if (home / "run/endpoint.json").exists():
                run(home, ["stop", "--json"])
            if child.poll() is None:
                child.kill()
            child.communicate(timeout=5)
        (path / "schemas/ping.input.json").write_text('{"type":42}')
        _, error = run(home, ["dev", "validate", path, "--json"], expected=1)
        self.assertIn("provides[0].input", json.loads(error)["error"])
        (path / "schemas/ping.input.json").unlink()
        _, error = run(home, ["dev", "validate", path, "--json"], expected=1)
        self.assertIn("schemas/ping.input.json", json.loads(error)["error"])

    def test_cli_event_json_stream_and_protocol_error_exit_codes(self):
        root, home = fresh()
        path, tool = self.init_tool(root, home, runtime="node", name="events")
        manifest = path / "hub.tool.toml"
        manifest.write_text(
            manifest.read_text() + '\n[events]\npublishes=["c09.ready"]\n'
        )
        entry = path / "main.js"
        entry.write_text(
            entry.read_text().replace(
                'if (message.method === "tool.invoke") {',
                'if (message.method === "tool.invoke") {\n'
                '      socket.write(JSON.stringify({jsonrpc:"2.0",'
                'method:"hub.event.publish",params:{topic:"c09.ready",'
                'data:{observed:true}}})+"\\n");',
            )
        )
        self.start(home)
        child = subprocess.Popen(
            [
                str(base.BIN / ("hub" + base.SUFFIX)),
                "events",
                "c09.ready",
                "--once",
                "--json",
            ],
            env=env(home),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        try:
            deadline = time.monotonic() + 10
            while child.poll() is None and time.monotonic() < deadline:
                run(home, ["call", tool + ".ping", "--json"])
            output, error = child.communicate(timeout=3)
            self.assertEqual(child.returncode, 0, error)
            self.assertTrue(json.loads(output)["data"]["observed"])
        finally:
            if child.poll() is None:
                child.kill()
            child.communicate(timeout=5)
        # 同一 CLI 映射真实 TCP 对端的协议负例，不通过字符串断言代替进程退出码。
        import threading

        cases = [
            (b"{bad\n", 100),
            (b'{"jsonrpc":"1.0","id":2,"result":{}}\n', 101),
            (b'{"jsonrpc":"2.0","id":99,"result":{}}\n', 101),
            (b'{"jsonrpc":"2.0","id":2,"result":{},"error":{}}\n', 101),
            (b'{"jsonrpc":"2.0","id":2,"error":{"code":"bad","message":"bad"}}\n', 101),
            (b'{"jsonrpc":"2.0","method":"$/unknown","params":{}}\n', 101),
            (
                b'{"jsonrpc":"2.0","method":"$/log","id":2,"params":{"invocation_id":"2","level":"info","message":"forged"}}\n',
                101,
            ),
        ]
        for rpc_code, exit_code in [
            (-32700, 100),
            (-32600, 101),
            (-32601, 102),
            (-32602, 103),
            (-32603, 104),
            (-32001, 110),
            (-32002, 111),
            (-32003, 112),
            (-32004, 113),
            (-32005, 114),
            (-32006, 115),
            (-32007, 116),
            (-32008, 117),
            (-32009, 118),
            (-32010, 119),
            (-32011, 120),
        ]:
            cases.append(
                (
                    json.dumps(
                        {
                            "jsonrpc": "2.0",
                            "id": 2,
                            "error": {
                                "code": rpc_code,
                                "message": "isolated RPC fixture",
                            },
                        }
                    ).encode()
                    + b"\n",
                    exit_code,
                )
            )
        for payload, code in cases:
            _, fake_home = fresh()
            with socket.socket() as server:
                server.bind(("127.0.0.1", 0))
                server.listen(1)
                server.settimeout(8)
                (fake_home / "run").mkdir()
                (fake_home / "run/endpoint.json").write_text(
                    json.dumps(
                        {
                            "host": "127.0.0.1",
                            "port": server.getsockname()[1],
                            "token": "isolated-fake",
                        }
                    )
                )
                failures = []

                def peer():
                    try:
                        with server.accept()[0] as connection:
                            connection.settimeout(8)
                            with connection.makefile("rb") as reader:
                                reader.readline()
                                connection.sendall(
                                    b'{"jsonrpc":"2.0","id":1,"result":{"session_id":"fake"}}\n'
                                )
                                reader.readline()
                                connection.sendall(payload)
                    except Exception as error:
                        failures.append(error)

                thread = threading.Thread(target=peer)
                thread.start()
                try:
                    run(fake_home, ["describe", "anything", "--json"], expected=code)
                finally:
                    thread.join(timeout=10)
                self.assertFalse(thread.is_alive())
                self.assertFalse(failures, failures)


class Codegen(unittest.TestCase):
    def test_three_language_client_provider_compile_and_do_not_overwrite(self):
        root, home = fresh()
        tool = root / "generated-tool"
        run(
            home,
            ["init", "tool", "--runtime", "python", "--mode", "daemon", tool, "--json"],
        )
        (tool / "schemas/ping.input.json").write_text(
            json.dumps(
                {
                    "type": "object",
                    "properties": {"message": {"type": "string"}},
                    "required": ["message"],
                    "additionalProperties": False,
                }
            )
        )
        (tool / "schemas/ping.output.json").write_text('{"type":"integer"}')
        generated = {}
        for lang in ("python", "ts", "rust"):
            output = root / lang
            run(
                home,
                [
                    "codegen",
                    "client",
                    "com.example.generated-tool.ping",
                    "--lang",
                    lang,
                    "--output",
                    output,
                    "--json",
                ],
                cwd=tool,
            )
            run(
                home,
                ["codegen", "provider", "--lang", lang, "--output", output, "--json"],
                cwd=tool,
            )
            before = {
                file.name: hashlib.sha256(file.read_bytes()).hexdigest()
                for file in output.iterdir()
            }
            run(
                home,
                ["codegen", "provider", "--lang", lang, "--output", output, "--json"],
                cwd=tool,
                expected=1,
            )
            self.assertEqual(
                before,
                {
                    file.name: hashlib.sha256(file.read_bytes()).hexdigest()
                    for file in output.iterdir()
                },
            )
            generated[lang] = output

        def command(args, cwd=ROOT):
            environment = env(home)
            child = subprocess.Popen(
                list(map(str, args)),
                cwd=str(cwd),
                env=environment,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
            )
            try:
                output = child.communicate(timeout=150)[0]
            except subprocess.TimeoutExpired:
                child.kill()
                child.communicate(timeout=5)
                raise
            print(subprocess.list2cmdline(list(map(str, args))), flush=True)
            print(output.decode("utf-8", "replace"), flush=True)
            self.assertEqual(child.returncode, 0)

        py = generated["python"]
        # 编译和业务绑定同时验证；3.7 不依赖 typing_extensions。
        probe = py / "probe.py"
        probe.write_text(
            """import importlib.util
import pathlib
root=pathlib.Path(__file__).parent
modules=[]
for name in ('hub_client','hub_provider'):
    spec=importlib.util.spec_from_file_location(name,str(root/(name+'.py')))
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);modules.append(module)
class Fake:
    def call(self, capability, payload):
        assert capability=='com.example.generated-tool.ping'
        assert payload=={'message':'ok'}
        return 42
    def add_capability(self, name, handler, **metadata):
        assert name=='ping'
        assert callable(handler)
        assert metadata['streaming'] is False
client,provider=modules
assert client.call(Fake(),{'message':'ok'})==42
provider.register(Fake())
print('generated Python compile/call/bind PASS')
""",
            encoding="utf-8",
        )
        command([sys.executable, "-I", "-B", probe])
        py37 = ROOT / "target/06-python37-portable/python.exe"
        if py37.is_file():
            command([py37, "-I", "-B", probe])
        else:
            print("Python3.7 generated code: NOT RUN (interpreter unavailable)")
        ts = generated["ts"]
        check = ts / "compatibility.ts"
        sdk = (ROOT / "sdks/typescript/src/index.ts").as_posix()
        check.write_text(
            'import type { HubClient } from "'
            + sdk
            + '";\nimport {call} from "./hub-client.ts";\n'
            'import {register} from "./hub-provider.ts";\n'
            "export async function compatible(client: HubClient): Promise<void> {\n"
            ' const value: number=await call(client,{message:"ok"});\n'
            " void value; await register(client); }\n"
        )
        node = NODE if NODE.is_file() else "node"
        command(
            [
                node,
                ROOT / "node_modules/typescript/bin/tsc",
                "--noEmit",
                "--strict",
                "--target",
                "ES2022",
                "--module",
                "NodeNext",
                "--moduleResolution",
                "NodeNext",
                "--allowImportingTsExtensions",
                "--skipLibCheck",
                *ts.glob("*.ts"),
            ]
        )
        command(
            [
                node,
                "--experimental-strip-types",
                "--input-type=module",
                "-e",
                "import {call} from "
                + json.dumps((ts / "hub-client.ts").as_uri())
                + '; const value=await call({invoke:async ()=>42},{message:"ok"});'
                ' if(value!==42) throw new Error("bad generated client");'
                ' console.log("Node22 generated TS startup PASS");',
            ]
        )
        # target 被根 eslint 忽略；用 stdin 和项目内虚拟文件名检查实际生成源码。
        for file in ts.glob("hub-*.ts"):
            child = subprocess.Popen(
                [
                    str(node),
                    str(ROOT / "node_modules/eslint/bin/eslint.js"),
                    "--stdin",
                    "--stdin-filename",
                    "crates/hub-cli/generated-c09.ts",
                ],
                cwd=str(ROOT),
                env=env(home),
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
            )
            try:
                output = child.communicate(file.read_bytes(), timeout=30)[0]
            except subprocess.TimeoutExpired:
                child.kill()
                child.communicate(timeout=5)
                raise
            print(output.decode("utf-8", "replace"), flush=True)
            self.assertEqual(child.returncode, 0)
        rust = generated["rust"]
        (rust / "Cargo.toml").write_text(
            '[package]\nname="c09-generated-'
            + uuid.uuid4().hex
            + '"\nversion="0.0.0"\nedition="2024"\n[lib]\npath="lib.rs"\n'
            '[dependencies]\nhub-sdk-rust={path="'
            + (ROOT / "crates/hub-sdk-rust").as_posix()
            + '"}\nserde_json="1"\n[workspace]\n'
        )
        (rust / "lib.rs").write_text("pub mod hub_client;\npub mod hub_provider;\n")
        command(
            [
                "cargo",
                "clippy",
                "--offline",
                "-j",
                "1",
                "--manifest-path",
                rust / "Cargo.toml",
                "--",
                "-D",
                "warnings",
            ]
        )
        # 生成物的 Python lint，使用标准库兼容目标及既有 Ruff，不额外安装工具。
        command(
            [
                ROOT / "sdks/python/.venv/Scripts/ruff.exe",
                "check",
                "--select",
                "E4,E7,E9,F",
                py / "hub_client.py",
                py / "hub_provider.py",
            ]
        )
        print("CODEGEN FIXTURE " + str(root), flush=True)


if __name__ == "__main__":
    unittest.main(verbosity=2)
