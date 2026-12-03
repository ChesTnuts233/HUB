"""C04/C05：真实持有 Child 的崩溃边界、迁移、daemon/SQLite 业务验收。

先 cargo build -p hub-cli --features test-hooks --locked --offline。
只验证进程崩溃，不代表断电。
"""
import concurrent.futures
import contextlib
import json
import os
from pathlib import Path
import queue
import shutil
import sqlite3
import subprocess
import sys
import time
import unittest
import uuid

ROOT = Path(__file__).resolve().parents[3]
TARGET = (ROOT / "target").resolve()
BIN = Path(os.environ.get("CARGO_TARGET_DIR", str(TARGET / "c04-target"))) / "debug"
if os.path.commonpath([str(BIN.resolve()), str(TARGET)]) != str(TARGET):
    raise RuntimeError("CARGO_TARGET_DIR outside project target")
SUFFIX = ".exe" if os.name == "nt" else ""
sys.path.insert(0, str(ROOT / "sdks/python/src"))
from hub_sdk import HubClient, HubError  # noqa: E402


def sql(home, statement, args=()):
    with contextlib.closing(
        sqlite3.connect(str(home / "data/hub.sqlite3"), timeout=4)
    ) as db:
        with db:
            return db.execute(statement, args).fetchall()


def environment(home, source=None, stage=None):
    home = home.resolve()
    if os.path.commonpath([str(home), str(TARGET)]) != str(TARGET):
        raise RuntimeError("HUB_HOME outside project target")
    result = dict(
        os.environ,
        HUB_HOME=str(home),
        TMP=str(TARGET / "test-tmp"),
        TEMP=str(TARGET / "test-tmp"),
    )
    result.pop("HUB_TEST_STAGE", None)
    if source:
        result["HUB_SOURCE"] = str(source)
    if stage:
        result["HUB_TEST_STAGE"] = stage
    return result


def spawn(home, args, source=None, stage=None):
    return subprocess.Popen(
        [str(BIN / ("hub" + SUFFIX))] + list(args),
        env=environment(home, source, stage),
        cwd=str(ROOT),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )


def finish(child, success=True):
    try:
        output, error = child.communicate(timeout=20)
    except subprocess.TimeoutExpired:
        child.kill()
        child.communicate(timeout=5)
        raise AssertionError("owned CLI child timed out")
    if success and child.returncode:
        raise AssertionError(error.decode("utf-8", errors="replace"))
    return output, error


def cli(home, args, source=None, success=True):
    return finish(spawn(home, args, source), success)


def checkpoint(home, child, stage):
    marker = home / "run/test-checkpoint/ready"
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        if marker.exists() and marker.read_text().split() == [str(child.pid), stage]:
            print("HANDSHAKE {} pid={}".format(stage, child.pid), flush=True)
            return
        if child.poll() is not None:
            raise AssertionError(
                "CLI exited before checkpoint: " + repr(child.communicate())
            )
        time.sleep(0.01)
    raise AssertionError("checkpoint not reached: " + stage)


def crash(home, args, source, stage):
    child = spawn(home, args, source, stage)
    try:
        checkpoint(home, child, stage)
    finally:
        if child.poll() is None:
            child.kill()
        child.communicate(timeout=5)


def fresh():
    root = TARGET / "test-tmp" / ("07-c04c05-" + uuid.uuid4().hex)
    home = root / "home"
    home.mkdir(parents=True)
    print("FIXTURE " + str(root), flush=True)
    return root, home


def package(
    path,
    tool="com.example.app",
    version="1.0.0",
    dependency=None,
    real=False,
    mode="daemon",
):
    (path / "schemas").mkdir(parents=True)
    executable = "main" + SUFFIX
    if real:
        shutil.copyfile(
            BIN / ("hub_cli_external_tool_fixture" + SUFFIX), path / executable
        )
        if os.name != "nt":
            (path / executable).chmod(0o755)
    else:
        (path / executable).write_bytes((tool + version).encode())
    for name in ("input", "output"):
        (path / "schemas" / (name + ".json")).write_text('{"type":"object"}')
    manifest = (
        '[tool]\nid="{}"\nname="test"\nversion="{}"\n'
        '[runtime]\nkind="exe"\nentry="{}"\nmode="{}"\n'
        '[[provides]]\nname="run"\ninput="schemas/input.json"\noutput="schemas/output.json"\n'
    ).format(tool, version, executable, mode)
    if dependency:
        manifest += (
            '\n[[requires]]\ncapability="com.example.dep.run"\nversion="{}"\n'.format(
                dependency
            )
        )
    if tool == "com.example.caller":
        manifest += (
            '\n[[requires]]\ncapability="com.example.persist.run"\nversion="*"\n'
            '[events]\nsubscribes=["hub.tool.upgraded"]\n'
        )
    (path / "hub.tool.toml").write_text(manifest)


def setup_versions(root, home):
    base, updates = root / "base", root / "updates"
    package(base / "dep", "com.example.dep")
    package(base / "app", dependency="^1")
    package(updates / "dep", "com.example.dep", "2.0.0")
    package(updates / "app", version="2.0.0", dependency="^2")
    cli(home, ["install", str(base / "app")])
    return base, updates


def recover(home, source, tool="com.example.app"):
    for _ in range(2):
        cli(home, ["upgrade", tool], source)
    assert sql(home, "SELECT COUNT(*) FROM install_operations")[0][0] == 0
    assert sql(home, "PRAGMA integrity_check")[0][0] == "ok"
    assert not list((home / "tools").glob(".install-*"))
    assert not list((home / "tools").glob(".uninstall-*"))
    cli(home, ["store", "verify"])


class Transactions(unittest.TestCase):
    def test_first_install_real_crash_boundaries(self):
        for stage in (
            "cas-object-written",
            "cas-object-published",
            "directory-materialized",
            "install-published",
            "sqlite-before-commit",
            "sqlite-committed",
        ):
            with self.subTest(stage=stage):
                root, home = fresh()
                source = root / "source"
                package(source / "stable", "com.example.stable")
                package(source / "dep", "com.example.dep")
                package(source / "app", dependency="^1")
                cli(home, ["install", str(source / "stable")])
                crash(home, ["install", str(source / "app")], source, stage)
                recover(home, source, "com.example.stable")
                committed = stage == "sqlite-committed"
                self.assertEqual(
                    sql(home, "SELECT COUNT(*) FROM installed_tools")[0][0],
                    3 if committed else 1,
                )
                self.assertEqual(
                    sql(home, "SELECT COUNT(*) FROM current_tools")[0][0],
                    3 if committed else 1,
                )
                self.assertTrue((home / "tools/com.example.stable/1.0.0").is_dir())
                for tool in ("app", "dep"):
                    self.assertEqual(
                        (home / "tools" / ("com.example." + tool) / "1.0.0").is_dir(),
                        committed,
                    )

    def test_dependency_cycles_conflicts_and_commit_failure_preserve_shared_versions(
        self
    ):
        root, home = fresh()
        source = root / "source"
        package(source / "dep", "com.example.dep")
        package(source / "stable", "com.example.stable", dependency="^1")
        package(source / "failing", "com.example.failing", dependency="^1")
        cli(home, ["install", str(source / "stable")])
        sql(
            home,
            "CREATE TRIGGER reject_install BEFORE INSERT ON installed_tools "
            "WHEN NEW.tool_id='com.example.failing' "
            "BEGIN SELECT RAISE(ABORT, 'injected install DB failure'); END",
        )
        child = spawn(home, ["install", str(source / "failing")])
        _, error = finish(child, success=False)
        self.assertNotEqual(child.returncode, 0)
        self.assertIn(b"injected install DB failure", error)
        recover(home, source, "com.example.stable")
        self.assertEqual(sql(home, "SELECT COUNT(*) FROM installed_tools"), [(2,)])
        self.assertFalse((home / "tools/com.example.failing/1.0.0").exists())
        sql(home, "DROP TRIGGER reject_install")
        updates = root / "updates"
        package(updates / "dep", "com.example.dep", "2.0.0")
        child = spawn(home, ["upgrade", "com.example.dep"], updates)
        finish(child, success=False)
        self.assertNotEqual(
            child.returncode, 0, "shared current must still satisfy installed callers"
        )
        child = spawn(home, ["uninstall", "com.example.dep"])
        finish(child, success=False)
        self.assertNotEqual(child.returncode, 0)
        self.assertEqual(
            sql(
                home,
                "SELECT version FROM current_tools " "WHERE tool_id='com.example.dep'",
            ),
            [("1.0.0",)],
        )
        # 真实 CLI 分别拒绝循环依赖、菱形跨分支版本冲突；无 journal 或目录半状态。
        for kind in ("cycle", "conflict"):
            graph = root / kind
            package(graph / "a", "com.example.a")
            package(graph / "b", "com.example.b")

            def require(path, capability, version="*"):
                with (path / "hub.tool.toml").open("a") as stream:
                    stream.write(
                        '\n[[requires]]\ncapability="{}"\nversion="{}"\n'.format(
                            capability, version
                        )
                    )

            require(graph / "a", "com.example.b.run")
            if kind == "cycle":
                require(graph / "b", "com.example.a.run")
            else:
                package(graph / "dep1", "com.example.shared")
                package(graph / "dep2", "com.example.shared", "2.0.0")
                require(graph / "a", "com.example.shared.run", "^1")
                require(graph / "b", "com.example.shared.run", "^2")
            child = spawn(home, ["install", str(graph / "a")])
            finish(child, success=False)
            self.assertNotEqual(child.returncode, 0, kind)
            self.assertEqual(sql(home, "SELECT COUNT(*) FROM installed_tools"), [(2,)])
            self.assertEqual(
                sql(home, "SELECT COUNT(*) FROM install_operations"), [(0,)]
            )
            self.assertFalse((home / "tools/com.example.a/1.0.0").exists())

    def test_install_upgrade_real_crash_boundaries(self):
        for stage in (
            "cas-object-written",
            "cas-object-published",
            "directory-materialized",
            "install-published",
            "sqlite-before-commit",
            "sqlite-committed",
        ):
            with self.subTest(stage=stage):
                root, home = fresh()
                base, updates = setup_versions(root, home)
                crash(home, ["upgrade", "com.example.app"], updates, stage)
                committed = stage == "sqlite-committed"
                recover(home, base)
                expected = "2.0.0" if committed else "1.0.0"
                self.assertEqual(
                    sql(
                        home,
                        "SELECT version FROM current_tools "
                        "WHERE tool_id='com.example.app'",
                    ),
                    [(expected,)],
                )
                self.assertEqual(
                    sql(
                        home,
                        "SELECT version FROM current_tools "
                        "WHERE tool_id='com.example.dep'",
                    ),
                    [(expected,)],
                )
                for tool in ("app", "dep"):
                    self.assertTrue(
                        (
                            home
                            / "tools"
                            / ("com.example." + tool)
                            / "1.0.0"
                            / "hub.tool.toml"
                        ).exists()
                    )
                    self.assertEqual(
                        (home / "tools" / ("com.example." + tool) / "2.0.0").exists(),
                        committed,
                    )
                self.assertEqual(
                    sql(home, "SELECT COUNT(*) FROM installed_tools")[0][0],
                    4 if committed else 2,
                )

    def test_uninstall_real_crash_boundaries(self):
        for stage in ("uninstall-staged", "uninstall-committed", "uninstall-cleaned"):
            with self.subTest(stage=stage):
                root, home = fresh()
                base, _ = setup_versions(root, home)
                crash(home, ["uninstall", "com.example.app"], base, stage)
                recover(home, base, "com.example.dep")
                kept = stage == "uninstall-staged"
                self.assertEqual((home / "tools/com.example.app/1.0.0").exists(), kept)
                self.assertEqual(
                    sql(
                        home,
                        "SELECT COUNT(*) FROM installed_tools "
                        "WHERE tool_id='com.example.app'",
                    )[0][0],
                    int(kept),
                )
                self.assertTrue((home / "tools/com.example.dep/1.0.0").is_dir())
                self.assertEqual(
                    sql(
                        home,
                        "SELECT version FROM current_tools "
                        "WHERE tool_id='com.example.dep'",
                    ),
                    [("1.0.0",)],
                )

    def test_rollback_real_commit_boundaries(self):
        for stage in ("rollback-before-commit", "rollback-committed"):
            with self.subTest(stage=stage):
                root, home = fresh()
                base, updates = setup_versions(root, home)
                cli(home, ["upgrade", "com.example.app"], updates)
                crash(home, ["rollback", "com.example.app"], base, stage)
                recover(home, base)
                self.assertEqual(
                    sql(
                        home,
                        "SELECT version FROM current_tools "
                        "WHERE tool_id='com.example.app'",
                    ),
                    [("1.0.0" if stage == "rollback-committed" else "2.0.0",)],
                )
                self.assertEqual(
                    sql(
                        home,
                        "SELECT version FROM current_tools "
                        "WHERE tool_id='com.example.dep'",
                    ),
                    [("1.0.0" if stage == "rollback-committed" else "2.0.0",)],
                )
                self.assertEqual(
                    sql(home, "SELECT COUNT(*) FROM installed_tools")[0][0], 4
                )

    def test_two_cli_lock_waiter_recovers_crashed_writer_and_shared_dependency(self):
        root, home = fresh()
        source = root / "sources"
        package(source / "dep", "com.example.dep")
        package(source / "a", "com.example.a", dependency="^1")
        package(source / "b", "com.example.b", dependency="^1")
        cli(home, ["install", str(source / "dep")])
        first = spawn(
            home, ["install", str(source / "a")], source, "sqlite-before-commit"
        )
        second = None
        try:
            checkpoint(home, first, "sqlite-before-commit")
            second = spawn(home, ["install", str(source / "b")], source)
            time.sleep(0.1)
            self.assertIsNone(
                second.poll(), "second CLI should be waiting for install.lock"
            )
            first.kill()
            first.communicate(timeout=5)
            finish(second)
        finally:
            for child in (first, second):
                if child is not None and child.poll() is None:
                    child.kill()
                    child.communicate(timeout=5)
        recover(home, source, "com.example.dep")
        self.assertEqual(
            sql(home, "SELECT tool_id FROM installed_tools ORDER BY tool_id"),
            [("com.example.b",), ("com.example.dep",)],
        )
        self.assertFalse((home / "tools/com.example.a/1.0.0").exists())
        self.assertEqual(len(list((home / "tools/com.example.dep").iterdir())), 1)

    def test_migrations_zero_one_two_crash_idempotence_and_unknown_version(self):
        for old in (0, 1, 2):
            with self.subTest(old=old):
                _, home = fresh()
                cli(home, ["plugin", "list", "--json"])
                sql(
                    home,
                    "INSERT INTO tool_config(tool_id,key,value) "
                    "VALUES ('a','theme','1'),('b','theme','2')",
                )
                for table in ("install_operations", "upgrade_notifications"):
                    sql(home, "DROP TABLE " + table)
                if old < 2:
                    sql(home, "DROP TABLE current_tools")
                sql(home, "DELETE FROM schema_migrations WHERE version > ?", (old,))
                sql(home, "PRAGMA user_version=" + str(old))
                crash(
                    home,
                    ["plugin", "list", "--json"],
                    None,
                    "migration-v3-before-commit",
                )
                self.assertEqual(sql(home, "PRAGMA user_version"), [(2,)])
                for _ in range(2):
                    cli(home, ["plugin", "list", "--json"])
                self.assertEqual(sql(home, "PRAGMA user_version"), [(3,)])
                self.assertEqual(
                    sql(home, "SELECT tool_id,value FROM tool_config ORDER BY tool_id"),
                    [("a", "1"), ("b", "2")],
                )
                sql(home, "PRAGMA user_version=4")
                child = spawn(home, ["plugin", "list", "--json"])
                _, error = finish(child, success=False)
                self.assertNotEqual(child.returncode, 0)
                self.assertIn(b"newer than supported", error)
                self.assertEqual(sql(home, "PRAGMA user_version"), [(4,)])


class Daemon(unittest.TestCase):
    def start(self, home):
        log = open(home / ("daemon-" + uuid.uuid4().hex + ".log"), "wb")
        child = subprocess.Popen(
            [str(BIN / ("hubd" + SUFFIX))],
            cwd=str(ROOT),
            env=environment(home),
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=log,
        )
        log.close()
        self.addCleanup(
            lambda: self.stop(home, child) if child.poll() is None else None
        )
        end = time.monotonic() + 15
        while not (home / "run/endpoint.json").exists():
            if child.poll() is not None or time.monotonic() >= end:
                raise AssertionError("hubd startup failed: " + str(home))
            time.sleep(0.02)
        return child

    def stop(self, home, child, expected=0):
        if child.poll() is None:
            try:
                cli(home, ["stop"])
                child.wait(timeout=20)
            finally:
                if child.poll() is None:
                    child.kill()
                    child.wait(timeout=5)
        self.assertEqual(child.returncode, expected)

    def client(self, home, tool="com.example.caller"):
        client = HubClient(endpoint=str(home / "run/endpoint.json"), tool_id=tool)
        if tool != "com.hub.cli":
            client.add_capability("run", lambda payload, _context: payload)
        client.connect()
        self.addCleanup(client.close)
        return client

    def test_upgrade_notification_old_instance_restart_and_sqlite_business(self):
        root, home = fresh()
        package(root / "base/app", "com.example.persist", real=True)
        package(root / "base/reader", "com.example.reader", mode="attached")
        package(root / "base/caller", "com.example.caller", mode="attached")
        package(root / "updates/app", "com.example.persist", "2.0.0", real=True)
        cli(home, ["install", str(root / "base/app")])
        cli(home, ["install", str(root / "base/reader")])
        cli(home, ["install", str(root / "base/caller")])
        daemon = self.start(home)
        caller, reader = self.client(home), self.client(home, "com.example.reader")
        caller.data_set("config/theme", {"owner": "cli"})
        reader.data_set("config/theme", {"owner": "reader"})
        caller.data_set("scene", "persisted-data")
        self.assertEqual(reader.data_get("config/theme"), {"owner": "reader"})
        self.assertEqual(
            caller.data_query({"kind": "config", "prefix": "theme"})["items"][0][
                "value"
            ],
            {"owner": "cli"},
        )
        self.assertTrue(caller.data_query({"kind": "directory"})["items"])
        self.assertEqual(caller.call("com.example.persist.run", {})["version"], "1.0.0")
        events = queue.Queue()
        caller.subscribe_event("hub.tool.upgraded", events.put)
        upgrade = spawn(
            home,
            ["upgrade", "com.example.persist"],
            root / "updates",
            "install-published",
        )
        try:
            checkpoint(home, upgrade, "install-published")
            self.assertEqual(
                caller.call("com.example.persist.run", {})["version"], "1.0.0"
            )
            (home / "run/test-checkpoint/resume").write_text("resume")
            finish(upgrade)
        finally:
            if upgrade.poll() is None:
                upgrade.kill()
                upgrade.communicate(timeout=5)
        event = events.get(timeout=5)
        self.assertEqual(event["tool_id"], "com.example.persist")
        self.assertEqual(event["to_version"], "2.0.0")
        self.assertEqual(caller.call("com.example.persist.run", {})["version"], "1.0.0")
        with concurrent.futures.ThreadPoolExecutor(max_workers=16) as executor:
            results = list(
                executor.map(
                    lambda value: caller.call(
                        "com.example.persist.run", {"index": value}
                    ),
                    range(1100),
                )
            )
        self.assertEqual(len(results), 1100)
        caller.close()
        reader.close()
        self.stop(home, daemon)
        self.assertEqual(sql(home, "SELECT COUNT(*) FROM call_records")[0][0], 1103)
        self.assertEqual(
            sql(home, "SELECT COUNT(*) FROM upgrade_notifications WHERE delivered=1")[
                0
            ][0],
            1,
        )
        daemon = self.start(home)
        caller, reader = self.client(home), self.client(home, "com.example.reader")
        self.assertEqual(caller.call("com.example.persist.run", {})["version"], "2.0.0")
        self.assertEqual(caller.data_get("config/theme"), {"owner": "cli"})
        self.assertEqual(reader.data_get("config/theme"), {"owner": "reader"})
        self.assertEqual(caller.data_get("scene"), "persisted-data")
        self.assertEqual(reader.data_get("scene"), None)
        rows = caller.data_query({"kind": "directory"})["items"]
        self.assertEqual(
            len([row for row in rows if row["tool_id"] == "com.example.persist"]), 2
        )
        caller.close()
        reader.close()
        self.stop(home, daemon)

    def test_plugin_database_authority_without_json_and_visible_audit_error(self):
        root, home = fresh()
        package(root / "source/app", "com.example.persist", real=True)
        package(root / "source/caller", "com.example.caller", mode="attached")
        cli(home, ["install", str(root / "source/app")])
        cli(home, ["install", str(root / "source/caller")])
        plugin = root / "plugin"
        plugin.mkdir()
        shutil.copyfile(
            BIN / ("hub_cli_external_plugin_fixture" + SUFFIX),
            plugin / ("plugin" + SUFFIX),
        )
        if os.name != "nt":
            (plugin / ("plugin" + SUFFIX)).chmod(0o755)
        (plugin / "hub.plugin.toml").write_text(
            'runtime="exe"\nentry="plugin'
            + SUFFIX
            + '"\n[plugin]\nid="com.example.plugin"\n'
            'name="test"\nversion="1.0.0"\n[[implements]]\nextension="middleware"\nid="test"\n'
        )
        legacy = home / "plugins/com.example.plugin.json"
        legacy.parent.mkdir()
        legacy.write_text(
            json.dumps(
                {
                    "id": "com.example.plugin",
                    "path": str(plugin),
                    "enabled": True,
                    "version": "1.0.0",
                }
            )
        )
        cli(home, ["plugin", "disable", "com.example.plugin"])
        self.assertTrue(
            json.loads(legacy.read_text())["enabled"],
            "legacy snapshot must not be rewritten",
        )
        self.assertFalse(
            json.loads(cli(home, ["plugin", "list", "--json"])[0])[0]["enabled"]
        )
        # 只删除本测试刚创建的旧格式输入，证明数据库不再依赖它；不清理任何旧fixture。
        legacy.unlink()
        cli(home, ["plugin", "enable", "com.example.plugin"])
        daemon = self.start(home)
        caller = self.client(home)
        self.assertEqual(
            json.loads(cli(home, ["plugin", "list", "--json"])[0])[0]["runtime_state"],
            "running",
        )
        sql(
            home,
            "CREATE TRIGGER reject_audit BEFORE INSERT ON call_records "
            "BEGIN SELECT RAISE(ABORT, 'injected audit DB failure'); END",
        )
        with self.assertRaises(HubError) as error:
            caller.call("com.example.persist.run", {})
        self.assertIn("injected audit DB failure", str(error.exception))
        caller.close()
        self.stop(home, daemon, expected=1)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if sys.argv[1:] == ["--production"]:
        root, home = fresh()
        package(root / "source")
        # 默认构建忽略测试阶段环境变量；有界等待同时捕获误启用的暂停入口。
        finish(
            spawn(home, ["install", str(root / "source")], stage="sqlite-before-commit")
        )
        assert not (home / "run/test-checkpoint/ready").exists()
        assert sql(home, "SELECT COUNT(*) FROM installed_tools") == [(1,)]
        print("PASS: production build ignores HUB_TEST_STAGE", flush=True)
    else:
        unittest.main(verbosity=2)
