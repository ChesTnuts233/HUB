"""C06：隔离真实 CLI、GitHub HTTP 模拟、制品签名与凭据边界。"""
import contextlib
import http.server
import io
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tarfile
import threading
import unittest
import uuid

ROOT = Path(__file__).resolve().parents[3]
TARGET = (ROOT / "target").resolve()
BIN = Path(os.environ.get("CARGO_TARGET_DIR", str(TARGET / "c04-target"))) / "debug"
if os.path.commonpath([str(BIN.resolve()), str(TARGET)]) != str(TARGET):
    raise RuntimeError("CARGO_TARGET_DIR outside target")
SUFFIX = ".exe" if os.name == "nt" else ""


def environment(home, **extra):
    home = home.resolve()
    if os.path.commonpath([str(home), str(TARGET)]) != str(TARGET):
        raise RuntimeError("HUB_HOME outside target")
    env = dict(os.environ)
    for key in (
        "HUB_GITHUB_TOKEN",
        "HUB_GITHUB_API_BASE",
        "HUB_SOURCE",
        "HUB_TEST_CREDENTIAL_TOKEN",
        "HUB_TEST_STAGE",
    ):
        env.pop(key, None)
    env.update(
        HUB_HOME=str(home),
        TMP=str(TARGET / "test-tmp"),
        TEMP=str(TARGET / "test-tmp"),
        HUB_TEST_CREDENTIAL_TOKEN="__none__",
    )
    env.update(extra)
    return env


def run(home, args, **extra):
    child = subprocess.Popen(
        [str(BIN / ("hub" + SUFFIX))] + args,
        cwd=str(ROOT),
        env=environment(home, **extra),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    try:
        output, error = child.communicate(timeout=35)
    except subprocess.TimeoutExpired:
        child.kill()
        child.communicate(timeout=5)
        raise AssertionError("owned CLI timed out")
    return child.returncode, output, error


def sql(home, statement):
    with contextlib.closing(sqlite3.connect(str(home / "data/hub.sqlite3"))) as db:
        return db.execute(statement).fetchall()


def package(path, version):
    (path / "schemas").mkdir(parents=True)
    (path / "main.exe").write_bytes(("payload-" + version).encode())
    for name in ("input", "output"):
        (path / "schemas" / (name + ".json")).write_text('{"type":"object"}')
    (path / "hub.tool.toml").write_text(
        '[tool]\nid="com.example.github"\nname="github"\nversion="' + version + '"\n'
        '[runtime]\nkind="exe"\nentry="main.exe"\nmode="daemon"\n'
        '[[provides]]\nname="run"\ninput="schemas/input.json"\noutput="schemas/output.json"\n'
    )


def archive(path):
    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w:gz") as stream:
        stream.add(str(path), arcname="owner-tool-commit", recursive=True)
    return output.getvalue()


def signature(home, path):
    child = subprocess.Popen(
        [str(BIN / "examples" / ("signature_fixture" + SUFFIX)), str(path)],
        cwd=str(ROOT),
        env=environment(home),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    try:
        output, error = child.communicate(timeout=15)
    except subprocess.TimeoutExpired:
        child.kill()
        child.communicate(timeout=5)
        raise AssertionError("owned signature fixture timed out")
    assert child.returncode == 0, error.decode("utf-8", errors="replace")
    return json.loads(output)


class Server:
    def __init__(self):
        self.requests = []
        self.version = "1.0.0"
        self.archives = {}
        self.mode = "fallback"
        self.signature = None
        self.expected_token = None
        self.fail_status = None
        self.routes = {}
        self.download_mode = None
        self.download_release = threading.Event()
        self.download_finished = threading.Event()
        owner = self

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def setup(self):
                super().setup()
                self.connection.settimeout(4)

            def log_message(self, *_args):
                pass

            def do_GET(self):
                owner.requests.append(
                    (
                        self.path,
                        self.headers.get("Authorization"),
                        self.headers.get("Accept"),
                    )
                )
                if self.path in owner.routes:
                    status, headers, body = owner.routes[self.path]
                elif owner.fail_status:
                    status, headers, body = owner.fail_status, {}, b""
                    if status in (403, 429):
                        headers = {
                            "x-ratelimit-remaining": "0",
                            "x-ratelimit-reset": "1800000000",
                            "Retry-After": "7",
                        }
                elif (
                    owner.expected_token is not None
                    and self.headers.get("Authorization")
                    != "Bearer " + owner.expected_token
                ):
                    status, headers, body = (
                        (404 if not self.headers.get("Authorization") else 401),
                        {},
                        b"",
                    )
                else:
                    status, headers, body = owner.resolve(self.path)
                if owner.download_mode and (
                    "/tarball/" in self.path or self.path == "/assets/archive"
                ):
                    self.send_response(status)
                    mode = owner.download_mode
                    if mode == "length-oversize":
                        self.send_header("Content-Length", str(len(body)))
                    elif mode == "truncated":
                        self.send_header("Content-Length", str(len(body)))
                    elif mode == "short-length":
                        self.send_header("Content-Length", "32")
                    elif mode.startswith("chunked"):
                        self.send_header("Transfer-Encoding", "chunked")
                    self.send_header("Connection", "close")
                    self.end_headers()
                    with contextlib.suppress(BrokenPipeError, ConnectionResetError):
                        if mode == "truncated":
                            self.wfile.write(body[:32])
                            self.wfile.flush()
                        elif mode == "short-length":
                            self.wfile.write(body)
                            self.wfile.flush()
                        elif mode == "chunked-boundary":
                            self.wfile.write(
                                ("%x\r\n" % len(body)).encode()
                                + body
                                + b"\r\n0\r\n\r\n"
                            )
                            self.wfile.flush()
                        else:
                            if mode == "chunked-oversize":
                                self.wfile.write(b"41\r\n" + body[:65] + b"\r\n")
                            elif mode == "unknown-oversize":
                                self.wfile.write(body[:65])
                            self.wfile.flush()
                            # 不发送余下归档；父测试先观察CLI限额错误，再允许退出。
                            owner.download_release.wait(timeout=15)
                    owner.download_finished.set()
                    return
                self.send_response(status)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Connection", "close")
                for name, value in headers.items():
                    self.send_header(name, value)
                self.end_headers()
                with contextlib.suppress(BrokenPipeError, ConnectionResetError):
                    self.wfile.write(body)

        self.http = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.http.daemon_threads = True
        self.http.block_on_close = False
        self.base = "http://127.0.0.1:" + str(self.http.server_address[1])
        self.thread = threading.Thread(
            target=self.http.serve_forever, kwargs={"poll_interval": 0.02}, daemon=True
        )
        self.thread.start()

    def resolve(self, path):
        headers = {"Content-Type": "application/json"}
        if "/releases/" in path:
            if self.mode == "no-release" or "feature%2F" in path:
                return 404, {}, b""
            assets = []
            if self.mode == "asset":
                assets.append(
                    {
                        "name": "hub-tool.tar.gz",
                        "url": self.base + "/assets/archive",
                        "browser_download_url": self.base + "/browser-must-not-be-used",
                    }
                )
            if self.signature is not None:
                assets.append(
                    {
                        "name": "hub.artifact.sig.json",
                        "url": self.base + "/assets/signature",
                    }
                )
            result = {
                "tag_name": "v" + self.version,
                "assets": assets,
                "tarball_url": self.base + "/repos/acme/tool/tarball/v" + self.version,
            }
            return 200, headers, json.dumps(result).encode()
        if path == "/repos/acme/tool/":
            return 200, headers, b'{"default_branch":"feature/work"}'
        if path == "/assets/signature":
            return 200, headers, json.dumps(self.signature).encode()
        if "/tarball/" in path or path == "/assets/archive":
            return 200, {"Content-Type": "application/octet-stream"}, self.archives[
                self.version
            ]
        return 404, {}, b""

    def close(self):
        self.http.shutdown()
        self.http.server_close()
        self.thread.join(timeout=3)
        if self.thread.is_alive():
            raise AssertionError("owned mock server did not stop")


class Github(unittest.TestCase):
    def setUp(self):
        self.root = TARGET / "test-tmp" / ("07-c06-" + uuid.uuid4().hex)
        self.home = self.root / "home"
        self.home.mkdir(parents=True)
        print("FIXTURE " + str(self.root), flush=True)
        self.server = Server()
        self.addCleanup(self.server.close)
        for version in ("1.0.0", "2.0.0"):
            path = self.root / version
            package(path, version)
            self.server.archives[version] = archive(path)

    def cli(self, args, success=True, **extra):
        code, output, error = run(
            self.home, args, HUB_GITHUB_API_BASE=self.server.base, **extra
        )
        if success:
            self.assertEqual(code, 0, error.decode("utf-8", errors="replace"))
        else:
            self.assertNotEqual(code, 0)
        return output, error

    def state(self, version, count):
        self.assertEqual(
            sql(
                self.home,
                "SELECT version FROM current_tools WHERE tool_id='com.example.github'",
            ),
            [(version,)],
        )
        self.assertEqual(
            sql(self.home, "SELECT COUNT(*) FROM installed_tools"), [(count,)]
        )
        self.assertEqual(
            sql(self.home, "SELECT COUNT(*) FROM install_operations"), [(0,)]
        )
        self.assertEqual(sql(self.home, "PRAGMA integrity_check"), [("ok",)])
        self.assertEqual(
            (
                self.home / "tools/com.example.github" / version / "main.exe"
            ).read_bytes(),
            ("payload-" + version).encode(),
        )
        self.assertFalse(list((self.home / "tools").glob(".install-*")))

    def baseline(self):
        self.cli(["install", str(self.root / "1.0.0")])
        self.state("1.0.0", 1)

    def test_streamed_archive_limits_reject_before_complete_body_and_preserve_install(
        self
    ):
        self.baseline()
        self.server.version = "2.0.0"
        config = self.home / "config.toml"
        config.write_text("source_archive_max_bytes=64\n", encoding="utf-8")
        for mode in ("length-oversize", "chunked-oversize", "unknown-oversize"):
            with self.subTest(mode=mode):
                self.server.download_release.clear()
                self.server.download_finished.clear()
                self.server.download_mode = mode
                try:
                    _, error = self.cli(
                        ["upgrade", "com.example.github"],
                        success=False,
                        HUB_SOURCE="https://github.com/acme/tool#v2.0.0",
                    )
                    self.assertIn(b"max_archive_bytes=64", error)
                    self.assertFalse(self.server.download_finished.is_set())
                    self.state("1.0.0", 1)
                    self.assertFalse(
                        (self.home / "tools/com.example.github/2.0.0").exists()
                    )
                    self.assertFalse(list((self.home / "store/tmp").glob("github-*")))
                finally:
                    self.server.download_release.set()
                    self.assertTrue(self.server.download_finished.wait(timeout=3))
        config.write_text(
            "source_archive_max_bytes="
            + str(len(self.server.archives["2.0.0"]))
            + "\n",
            encoding="utf-8",
        )
        for mode in ("truncated", "short-length"):
            self.server.download_mode = mode
            self.cli(
                ["upgrade", "com.example.github"],
                success=False,
                HUB_SOURCE="https://github.com/acme/tool#v2.0.0",
            )
            self.state("1.0.0", 1)
            self.assertFalse(list((self.home / "store/tmp").glob("github-*")))
        self.server.download_mode = "chunked-boundary"
        self.cli(
            ["upgrade", "com.example.github"],
            HUB_SOURCE="https://github.com/acme/tool#v2.0.0",
        )
        self.state("2.0.0", 2)
        self.assertFalse(list((self.home / "store/tmp").glob("github-*")))

    def test_source_fallback_complete_lifecycle_tag_branch_and_default_branch(self):
        self.cli(["install", "https://github.com/acme/tool#v1.0.0"])
        self.state("1.0.0", 1)
        self.assertIn(
            "/repos/acme/tool/releases/tags/v1.0.0",
            [item[0] for item in self.server.requests],
        )
        self.server.version = "2.0.0"
        self.cli(
            ["upgrade", "com.example.github"],
            HUB_SOURCE="https://github.com/acme/tool#feature/work",
        )
        self.state("2.0.0", 2)
        self.assertIn(
            "/repos/acme/tool/tarball/feature%2Fwork",
            [item[0] for item in self.server.requests],
        )
        self.cli(["rollback", "com.example.github"])
        self.state("1.0.0", 2)
        self.cli(["uninstall", "com.example.github"])
        self.assertEqual(sql(self.home, "SELECT COUNT(*) FROM current_tools"), [(0,)])
        self.assertFalse((self.home / "tools/com.example.github").exists())
        self.server.mode = "no-release"
        self.cli(["install", "https://github.com/acme/tool"])
        self.state("2.0.0", 1)
        paths = [item[0] for item in self.server.requests]
        self.assertIn("/repos/acme/tool/", paths)
        self.assertIn("/repos/acme/tool/tarball/feature%2Fwork", paths)

    def test_signed_sidecar_trusted_upgrade_and_release_source_fallback(self):
        self.baseline()
        signed = signature(self.home, self.root / "2.0.0")
        self.server.signature = signed["signature"]
        # 既有制品描述不参与自我哈希，必须与实际 payload 完整一致。
        (self.root / "2.0.0/hub.artifact.json").write_text(
            json.dumps(signed["artifact"])
        )
        self.server.archives["2.0.0"] = archive(self.root / "2.0.0")
        (self.home / "trusted-keys.json").write_text(
            json.dumps(
                {
                    "trusted_keys": {"test-key": signed["public_key"]},
                    "require_signature": True,
                }
            )
        )
        self.server.mode = "asset"
        self.server.version = "2.0.0"
        self.cli(
            ["upgrade", "com.example.github"], HUB_SOURCE="https://github.com/acme/tool"
        )
        self.state("2.0.0", 2)
        paths = [item[0] for item in self.server.requests]
        self.assertIn("/assets/signature", paths)
        self.assertIn("/assets/archive", paths)
        self.assertNotIn("/browser-must-not-be-used", paths)
        self.cli(["uninstall", "com.example.github"])
        self.server.mode = "fallback"
        self.cli(["install", "https://github.com/acme/tool"])
        self.state("2.0.0", 1)
        self.cli(["uninstall", "com.example.github"])
        self.server.signature = None
        (self.root / "2.0.0/hub.artifact.sig.json").write_text(
            json.dumps(signed["signature"])
        )
        self.server.archives["2.0.0"] = archive(self.root / "2.0.0")
        self.server.mode = "no-release"
        self.cli(["install", "https://github.com/acme/tool#feature/work"])
        self.state("2.0.0", 1)

    def test_signature_rejections_never_publish_or_switch_current(self):
        self.baseline()
        signed = signature(self.home, self.root / "2.0.0")
        (self.home / "trusted-keys.json").write_text(
            json.dumps(
                {
                    "trusted_keys": {"test-key": signed["public_key"]},
                    "require_signature": True,
                }
            )
        )
        self.server.version = "2.0.0"
        self.server.mode = "asset"
        original = self.server.archives["2.0.0"]
        for scenario in (
            "bad-signature",
            "tampered",
            "untrusted",
            "missing",
            "malformed",
            "embedded-conflict",
            "manifest-mismatch",
            "oversized-sidecar",
        ):
            with self.subTest(scenario=scenario):
                self.server.archives["2.0.0"] = original
                self.server.signature = dict(signed["signature"])
                if scenario == "bad-signature":
                    self.server.signature["signature"] = "00" * 64
                elif scenario == "untrusted":
                    self.server.signature["key_id"] = "untrusted-key"
                elif scenario == "missing":
                    self.server.signature = None
                elif scenario == "malformed":
                    self.server.signature = {"invalid": True}
                elif scenario == "oversized-sidecar":
                    self.server.signature["padding"] = "x" * 70_000
                elif scenario == "tampered":
                    payload = self.root / "2.0.0/main.exe"
                    payload.write_bytes(b"tampered payload")
                    self.server.archives["2.0.0"] = archive(self.root / "2.0.0")
                    payload.write_bytes(b"payload-2.0.0")
                elif scenario == "embedded-conflict":
                    embedded = self.root / "2.0.0/hub.artifact.sig.json"
                    embedded.write_text(
                        json.dumps({"key_id": "other", "signature": "00" * 64})
                    )
                    self.server.archives["2.0.0"] = archive(self.root / "2.0.0")
                    embedded.unlink()  # 只移除刚创建的本轮输入。
                elif scenario == "manifest-mismatch":
                    metadata = self.root / "2.0.0/hub.artifact.json"
                    invalid = json.loads(json.dumps(signed["artifact"]))
                    invalid["files"][0]["hash"] = "00" * 32
                    metadata.write_text(json.dumps(invalid))
                    self.server.archives["2.0.0"] = archive(self.root / "2.0.0")
                    metadata.unlink()
                self.cli(
                    ["upgrade", "com.example.github"],
                    success=False,
                    HUB_SOURCE="https://github.com/acme/tool",
                )
                self.state("1.0.0", 1)
                self.assertFalse(
                    (self.home / "tools/com.example.github/2.0.0").exists()
                )

    def test_private_token_priority_missing_wrong_and_rate_limit_redacted(self):
        self.server.mode = "asset"
        self.server.expected_token = "fixture-environment"
        self.cli(
            ["install", "https://github.com/acme/tool"],
            HUB_GITHUB_TOKEN="fixture-environment",
            HUB_TEST_CREDENTIAL_TOKEN="fixture-storage",
        )
        self.state("1.0.0", 1)
        self.cli(["uninstall", "com.example.github"])
        self.server.expected_token = "fixture-storage"
        self.cli(
            ["install", "https://github.com/acme/tool"],
            HUB_TEST_CREDENTIAL_TOKEN="fixture-storage",
        )
        self.state("1.0.0", 1)
        self.server.version = "2.0.0"
        for token in (None, "fixture-wrong"):
            extra = {} if token is None else {"HUB_GITHUB_TOKEN": token}
            output, error = self.cli(
                ["upgrade", "com.example.github"],
                success=False,
                HUB_SOURCE="https://github.com/acme/tool",
                **extra,
            )
            self.assertNotIn(b"fixture-wrong", output + error)
            self.assertIn(b"HTTP", error)
            self.assertIn(("凭据" if token is None else "鉴权").encode(), error)
            self.state("1.0.0", 1)
        self.server.routes["/repos/acme/tool/releases/latest"] = (
            403,
            {"x-ratelimit-remaining": "4999", "x-ratelimit-reset": "1800000000"},
            b"",
        )
        _, denied = self.cli(
            ["upgrade", "com.example.github"],
            success=False,
            HUB_SOURCE="https://github.com/acme/tool",
        )
        self.assertIn("鉴权".encode(), denied)
        self.assertNotIn("限流".encode(), denied)
        del self.server.routes["/repos/acme/tool/releases/latest"]
        for status in (403, 429):
            self.server.fail_status = status
            output, error = self.cli(
                ["upgrade", "com.example.github"],
                success=False,
                HUB_SOURCE="https://github.com/acme/tool",
                HUB_GITHUB_TOKEN="fixture-do-not-log",
            )
            self.assertIn(b"reset=1800000000", error)
            self.assertIn(b"retry-after=7", error)
            self.assertNotIn(b"fixture-do-not-log", output + error)
            self.state("1.0.0", 1)
        for path in self.home.rglob("*"):
            if path.is_file():
                self.assertNotIn(b"fixture-storage", path.read_bytes(), str(path))

    def test_auth_header_same_origin_redirect_cross_origin_and_no_reintroduction(self):
        peer = Server()
        self.addCleanup(peer.close)
        self.server.mode = "asset"
        blob = self.server.archives["1.0.0"]
        self.server.routes["/assets/archive"] = (302, {"Location": "/download"}, b"")
        self.server.routes["/download"] = (
            302,
            {"Location": peer.base + "/external?opaque=fixture-signed-query"},
            b"",
        )
        peer.routes["/external?opaque=fixture-signed-query"] = (
            302,
            {"Location": self.server.base + "/back"},
            b"",
        )
        self.server.routes["/back"] = (200, {}, blob)
        self.cli(
            ["install", "https://github.com/acme/tool"],
            HUB_GITHUB_TOKEN="fixture-private",
        )
        self.state("1.0.0", 1)
        for path, auth, accept in self.server.requests:
            if path == "/back":
                self.assertIsNone(auth)
            else:
                self.assertEqual(auth, "Bearer fixture-private")
            if path == "/assets/archive":
                self.assertEqual(accept, "application/octet-stream")
        self.assertTrue(peer.requests)
        self.assertTrue(all(auth is None for _, auth, _ in peer.requests))
        self.cli(["uninstall", "com.example.github"])
        # 资产元数据直接给出另一源 URL 时也不发送私有凭据。
        release = {
            "assets": [{"name": "hub-tool.tar.gz", "url": peer.base + "/direct"}]
        }
        self.server.routes["/repos/acme/tool/releases/latest"] = (
            200,
            {},
            json.dumps(release).encode(),
        )
        peer.routes["/direct"] = (200, {}, blob)
        self.cli(
            ["install", "https://github.com/acme/tool"],
            HUB_GITHUB_TOKEN="fixture-private",
        )
        self.state("1.0.0", 1)
        self.assertTrue(all(auth is None for _, auth, _ in peer.requests))

    def test_redirect_rejection_loop_bound_and_error_redaction_preserve_current(self):
        self.baseline()
        self.server.mode = "asset"
        self.server.version = "2.0.0"
        for location in (
            "http://example.com/archive?fixture-sensitive-query",
            self.server.base.replace("http://", "http://user:fixture-url-secret@")
            + "/archive",
            "/assets/archive",
        ):
            with self.subTest(
                location_kind="loop" if location.startswith("/") else "unsafe-url"
            ):
                self.server.routes["/assets/archive"] = (
                    302,
                    {"Location": location},
                    b"",
                )
                output, error = self.cli(
                    ["upgrade", "com.example.github"],
                    success=False,
                    HUB_SOURCE="https://github.com/acme/tool",
                    HUB_GITHUB_TOKEN="fixture-header-secret",
                )
                for token in (
                    b"fixture-sensitive-query",
                    b"fixture-url-secret",
                    b"fixture-header-secret",
                ):
                    self.assertNotIn(token, output + error)
                self.state("1.0.0", 1)
        _, error = self.cli(
            ["upgrade", "com.example.github"],
            success=False,
            HUB_SOURCE="https://github.com/acme/tool",
            HUB_GITHUB_TOKEN="fixture bad secret",
        )
        self.assertNotIn(b"fixture bad secret", error)
        self.state("1.0.0", 1)

    def production_fixture_env_ignored(self):
        self.server.mode = "asset"
        self.server.expected_token = "fixture-test-only"
        # 正常构建没有此替身入口，loopback API 不访问真实系统凭据。
        self.cli(
            ["install", "https://github.com/acme/tool"],
            success=False,
            HUB_TEST_CREDENTIAL_TOKEN="fixture-test-only",
        )
        self.assertTrue(self.server.requests)
        self.assertTrue(all(auth is None for _, auth, _ in self.server.requests))
        self.assertFalse((self.home / "tools/com.example.github").exists())


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if "--production" in sys.argv:
        sys.argv.remove("--production")
        unittest.main(defaultTest="Github.production_fixture_env_ignored", verbosity=2)
    else:
        unittest.main(verbosity=2)
