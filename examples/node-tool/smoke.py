"""实际启动 Node 示例并验证握手、注册、进度和能力；对端为受控 TCP mock。"""
import argparse
import json
import os
import socket
import subprocess
import tempfile
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--node", required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    target = (root / "target").resolve()
    (target / "test-tmp").mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(
        prefix="06-runtime-node-", dir=str(target / "test-tmp")
    ) as temp:
        home = Path(temp) / "hub-home"
        home.mkdir()
        environment = dict(os.environ)
        environment.update(HUB_HOME=str(home), TMP=temp, TEMP=temp)
        if os.path.commonpath([str(home.resolve()), str(target)]) != str(target):
            raise RuntimeError("HUB_HOME escaped project target")
        version = subprocess.run(
            [args.node, "--version"],
            cwd=str(root),
            env=environment,
            capture_output=True,
            timeout=5,
            check=True,
        )
        print("Node: " + version.stdout.decode().strip(), flush=True)
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen(1)
            listener.settimeout(5)
            environment.update(
                HUB_ENDPOINT="127.0.0.1:" + str(listener.getsockname()[1]),
                HUB_TOKEN="smoke-token",
                HUB_TOOL_ID="com.example.node",
            )
            # 每次 spawn 前校验隔离边界；只回收本轮持有的 Child。
            if os.path.commonpath([str(home.resolve()), str(target)]) != str(target):
                raise RuntimeError("HUB_HOME escaped project target")
            command = [
                args.node,
                "--experimental-strip-types",
                "examples/node-tool/main.mjs",
            ]
            print("COMMAND: " + subprocess.list2cmdline(command), flush=True)
            child = subprocess.Popen(
                command,
                cwd=str(root),
                env=environment,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            try:
                connection, _ = listener.accept()
                connection.settimeout(5)
                with connection, connection.makefile("rwb") as stream:

                    def receive():
                        frame = stream.readline(8193)
                        if not frame or not frame.endswith(b"\n"):
                            raise RuntimeError("missing or oversized example frame")
                        return json.loads(frame)

                    def send(message):
                        stream.write(
                            json.dumps(dict(jsonrpc="2.0", **message)).encode() + b"\n"
                        )
                        stream.flush()

                    hello = receive()
                    assert hello["method"] == "hub.hello", hello
                    assert hello["params"]["tool_id"] == "com.example.node", hello
                    assert hello["params"]["token"] == "smoke-token", hello
                    send(
                        {
                            "id": hello["id"],
                            "result": {
                                "session_id": "runtime-smoke",
                                "version": {"major": 1, "minor": 0},
                            },
                        }
                    )
                    registration = receive()
                    assert registration["method"] == "hub.register", registration
                    assert (
                        registration["params"]["provides"][0]["name"] == "echo"
                    ), registration
                    send({"id": registration["id"], "result": {}})
                    send(
                        {
                            "id": 7,
                            "method": "tool.invoke",
                            "params": {
                                "invocation_id": "smoke-7",
                                "capability": "com.example.node.echo",
                                "input": {"smoke": True},
                            },
                        }
                    )
                    progress = receive()
                    assert progress["method"] == "$/progress", progress
                    assert progress["params"]["progress"] == 0.5, progress
                    result = receive()
                    assert result["id"] == 7 and result["result"]["output"] == {
                        "smoke": True
                    }, result
                    print(
                        "PASS: example handshake/register/provider progress/output",
                        flush=True,
                    )
            finally:
                # 示例为常驻工具；验收后终止本次持有的进程，不探查其他进程。
                if child.poll() is None:
                    child.terminate()
                try:
                    stdout, stderr = child.communicate(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    stdout, stderr = child.communicate(timeout=5)
                print(stdout.decode("utf-8", errors="replace"), end="")
                print(stderr.decode("utf-8", errors="replace"), end="")
                print("Owned example child reaped: " + str(child.returncode))


if __name__ == "__main__":
    main()
