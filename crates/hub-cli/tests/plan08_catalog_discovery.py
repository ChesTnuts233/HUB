"""真实CLI可安装目录：隔离loopback GitHub API，不创建公网仓库、不读取系统凭据。"""
import argparse
import io
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tarfile
import threading
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, required=True)
    args = parser.parse_args()
    workspace = Path(__file__).resolve().parents[3]
    target = (workspace / "target").resolve()
    executable = args.bin.resolve()
    assert executable.is_relative_to(target), executable
    root = target / "test-tmp" / ("catalog-github-" + uuid.uuid4().hex)
    hub_home = root / "home"
    package = root / "source"
    temp = root / "temp"
    for path in (hub_home, package, temp):
        path.mkdir(parents=True, exist_ok=False)
    manifest = ('[tool]\nid="com.example.update"\nname="Update"\nversion="1.0.0"\n'
                '[runtime]\nkind="exe"\nmode="oneshot"\nentry="tool.exe"\n'
                '[[provides]]\nname="run"\ninput="schema.json"\noutput="schema.json"\n')
    (package / "hub.tool.toml").write_text(manifest, encoding="utf-8")
    (package / "schema.json").write_text("{}", encoding="utf-8")
    (package / "tool.exe").write_bytes(b"fixture-not-executed")
    state = {"version": "1.1.0", "tool": "com.example.update", "fail": False}
    requests = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            requests.append(self.path)
            assert "Authorization" not in self.headers, "anonymous leaked authorization"
            if state["fail"]:
                self.send_response(403)
                self.send_header("x-ratelimit-remaining", "0")
                self.send_header("x-ratelimit-reset", "12345")
                body = b""
            elif self.path.startswith("/repos/acme/tool/releases/"):
                body = json.dumps({"tag_name": "v99.0.0", "assets": [],
                                   "tarball_url": base + "/archive"}).encode()
                self.send_response(200)
            elif self.path == "/archive":
                archive = io.BytesIO()
                with tarfile.open(fileobj=archive, mode="w:gz") as bundle:
                    files = {
                        "hub.tool.toml": manifest.replace('version="1.0.0"', 'version="' + state["version"] + '"').replace("com.example.update", state["tool"]).encode(),
                        "schema.json": b"{}", "tool.exe": b"fixture-not-executed",
                    }
                    for name, value in files.items():
                        info = tarfile.TarInfo(name)
                        info.size = len(value)
                        bundle.addfile(info, io.BytesIO(value))
                body = archive.getvalue()
                self.send_response(200)
            else:
                self.send_response(404)
                body = b""
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.daemon_threads = True
    base = "http://127.0.0.1:" + str(server.server_port)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    environment = os.environ.copy()
    environment.update(HUB_HOME=str(hub_home), TEMP=str(temp), TMP=str(temp),
                       HUB_GITHUB_API_BASE=base, HUB_GITHUB_AUTH_MODE="anonymous",
                       HUB_GITHUB_TOKEN="must-not-send-this-fixture-token")
    environment.pop("HUB_SOURCE", None)

    def run(*arguments, success=True):
        child = subprocess.Popen([str(executable), *arguments, "--json"], env=environment,
                                 stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        print("OWNED_CLI", child.pid, executable, flush=True)
        try:
            stdout, stderr = child.communicate(timeout=40)
        except BaseException:
            child.kill()
            child.communicate(timeout=3)
            raise
        assert (child.returncode == 0) == success, (arguments, child.returncode, stderr.decode())
        return json.loads(stdout if success else stderr)

    def installed_state():
        with sqlite3.connect(hub_home / "data/hub.sqlite3") as connection:
            return tuple(connection.execute("SELECT * FROM " + table).fetchall()
                         for table in ("installed_tools", "current_tools", "install_operations"))

    try:
        run("install", str(package))
        before = installed_state()
        result = run("catalog-list", "https://github.com/acme/tool#fixed-v1")
        assert len(result) == 1, result
        assert result[0]["toolId"] == "com.example.update" and result[0]["version"] == "1.1.0", result
        assert "v99.0.0" not in json.dumps(result), "release tag must not replace manifest version"
        assert requests == ["/repos/acme/tool/releases/tags/fixed-v1", "/archive"], requests
        assert installed_state() == before, "catalog-list changed installation/current/journal"
        state["tool"] = "com.example.other"
        result = run("catalog-list", "https://github.com/acme/tool")
        assert result[0]["toolId"] == "com.example.other", result
        assert "/repos/acme/tool/releases/latest" in requests
        state["fail"] = True
        failure = run("catalog-list", "https://github.com/acme/tool", success=False)
        assert "限流" in failure["error"], failure
        assert installed_state() == before
        state["fail"] = False
        state["tool"] = "com.example.update"
        run("catalog-install", "https://github.com/acme/tool#fixed-v1", "com.example.update", "9.9.9", success=False)
        assert installed_state() == before, "missing candidate install mutated current"
        result = run("catalog-install", "https://github.com/acme/tool#fixed-v1", "com.example.update", "1.1.0")
        assert result["id"] == "com.example.update" and result["version"] == "1.1.0", result
        assert (hub_home / "tools/com.example.update/1.1.0/hub.artifact.json").is_file()
        empty = root / "empty-source"
        empty.mkdir()
        assert run("catalog-list", str(empty.resolve())) == [], "successful empty differs from source failure"
        print("PASS actual CLI catalog: explicit ref/latest, manifest summaries not tags, anonymous, rate limit, exact selected install, empty vs failure")
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=3)
        assert not thread.is_alive()
        print("FIXTURE", root)
        print("CLEANUP owned CLI reaped; loopback observer closed; fixture preserved")


if __name__ == "__main__":
    main()
