"""C07/C08：CAS 封装真实 CLI 与持有 Child/锁屏障的独立进程竞争。

只验证进程崩溃；跨卷仅 EXDEV 注入单测，不能替代真实第二卷。
"""
import json
from pathlib import Path
import subprocess
import sys
import time
import unittest
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "crates/hub-cli/tests"))
import c04c05_e2e as base  # noqa: E402
import c06_e2e as trust  # noqa: E402


class CasProcesses(unittest.TestCase):
    def fresh(self):
        root = base.TARGET / "test-tmp" / ("07-c07c08-" + uuid.uuid4().hex)
        home = root / "home"
        home.mkdir(parents=True)
        print("FIXTURE " + str(root), flush=True)
        return root, home

    def spawn(self, home, args, stage=None, cli=False):
        executable = (
            base.BIN / ("hub" + base.SUFFIX)
            if cli
            else base.BIN / "examples" / ("cas_process_fixture" + base.SUFFIX)
        )
        # base.environment 在每次 spawn 前校验绝对 HUB_HOME 位于项目 target。
        child = subprocess.Popen(
            [str(executable)] + list(map(str, args)),
            env=base.environment(home, stage=stage),
            cwd=str(ROOT),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        self.addCleanup(self.reap, child)
        return child

    @staticmethod
    def reap(child):
        if child.poll() is None:
            child.kill()
        child.communicate(timeout=5)

    def finish(self, child):
        output, _ = base.finish(child)
        return output

    def fixture(self, home, args):
        return self.finish(self.spawn(home, args))

    def signal(self, home, child, name):
        marker = home / "run/test-signals" / (str(child.pid) + "-" + name)
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if marker.exists():
                print("LOCK HANDSHAKE {} pid={}".format(name, child.pid), flush=True)
                return
            if child.poll() is not None:
                self.fail(
                    "owned child exited before lock handshake: "
                    + repr(child.communicate())
                )
            time.sleep(0.01)  # 只轮询有期限的实际锁信号，不猜测进程时序。
        self.fail("lock handshake timed out: " + name)

    @staticmethod
    def resume(home):
        (home / "run/test-checkpoint/resume").write_text("resume")

    def verify_installed(self, home, tool, version="1.0.0"):
        self.assertEqual(
            base.sql(
                home, "SELECT version FROM current_tools WHERE tool_id=?", (tool,)
            ),
            [(version,)],
        )
        manifest = json.loads(
            (home / "tools" / tool / version / "hub.artifact.json").read_text()
        )
        for item in manifest["files"]:
            path = home / "store/objects" / item["hash"][:2] / item["hash"]
            self.assertTrue(path.is_file())
            self.assertEqual(path.stat().st_size, item["size"])
        self.fixture(home, ["verify"])
        self.assertEqual(base.sql(home, "PRAGMA integrity_check"), [("ok",)])
        self.assertEqual(
            base.sql(home, "SELECT COUNT(*) FROM install_operations"), [(0,)]
        )
        return manifest

    def test_cas_signed_archive_real_cli_install_upgrade_rollback_uninstall(self):
        root, home = self.fresh()
        pack_home = root / "pack-home"
        pack_home.mkdir()
        archives = []
        public_key = None
        for version in ("1.0.0", "2.0.0"):
            path = root / version
            base.package(path, tool="com.example.bundle", version=version)
            signed = trust.signature(pack_home, path)
            public_key = signed["public_key"]
            (path / "hub.artifact.sig.json").write_text(json.dumps(signed["signature"]))
            archive = root / (version + ".tar.zst")
            exported = json.loads(self.fixture(pack_home, ["pack", path, archive]))
            self.assertEqual(exported["signature"], signed["signature"])
            self.assertEqual(exported["version"], 1)
            archives.append(archive)
        (home / "trusted-keys.json").write_text(
            json.dumps(
                {"trusted_keys": {"test-key": public_key}, "require_signature": True}
            )
        )
        base.cli(home, ["install", str(archives[0])])
        self.verify_installed(home, "com.example.bundle")
        corrupt = root / "corrupt.tar.zst"
        corrupt.write_bytes(archives[1].read_bytes()[:-8])
        child = self.spawn(home, ["upgrade", "com.example.bundle"], cli=True)
        # 未配置来源的独立负例不能改变已安装状态。
        base.finish(child, success=False)
        self.assertNotEqual(child.returncode, 0)
        base.cli(home, ["upgrade", "com.example.bundle"], source=corrupt, success=False)
        self.verify_installed(home, "com.example.bundle")
        self.assertFalse((home / "tools/com.example.bundle/2.0.0").exists())
        base.cli(home, ["upgrade", "com.example.bundle"], source=archives[1])
        self.verify_installed(home, "com.example.bundle", "2.0.0")
        base.cli(home, ["rollback", "com.example.bundle"])
        self.verify_installed(home, "com.example.bundle")
        base.cli(home, ["uninstall", "com.example.bundle"])
        self.assertFalse((home / "tools/com.example.bundle").exists())
        self.assertEqual(base.sql(home, "SELECT COUNT(*) FROM current_tools"), [(0,)])

    def test_gc_waits_until_root_publication_and_survives_writer_crash(self):
        for stage, kill in (
            ("cas-before-root", False),
            ("cas-before-root", True),
            ("cas-after-root", True),
        ):
            with self.subTest(stage=stage, crash=kill):
                root, home = self.fresh()
                source = root / "source"
                source.mkdir()
                (source / "payload").write_bytes(b"shared bytes")
                writer = self.spawn(home, ["lease-publish", source], stage)
                base.checkpoint(home, writer, stage)
                gc = self.spawn(home, ["gc"])
                self.signal(home, gc, "gc-blocked")
                self.assertTrue(list((home / "store/objects").glob("*/*")))
                if kill:
                    self.reap(writer)
                else:
                    self.resume(home)
                    self.finish(writer)
                self.finish(gc)
                if stage == "cas-before-root" and kill:
                    self.assertFalse(list((home / "store/objects").glob("*/*")))
                else:
                    self.assertEqual(self.fixture(home, ["verify"]).strip(), b"1")
                    self.assertEqual(
                        (home / "tools/fixture/1.0.0/payload").read_bytes(),
                        b"shared bytes",
                    )

    def test_put_crash_releases_locks_and_other_process_can_write(self):
        for stage in ("cas-object-written", "cas-object-published"):
            with self.subTest(stage=stage):
                root, home = self.fresh()
                source = root / "payload"
                source.write_bytes(b"write crash")
                writer = self.spawn(home, ["put", source], stage)
                base.checkpoint(home, writer, stage)
                gc = self.spawn(home, ["gc"])
                self.signal(home, gc, "gc-blocked")
                self.reap(writer)
                self.finish(gc)
                self.fixture(home, ["put", source])
                self.assertEqual(self.fixture(home, ["verify"]).strip(), b"1")
                self.assertTrue((home / "store/.gc.lock").exists())
                self.assertTrue((home / "store/.cas.lock").exists())

    def test_multiple_put_processes_deduplicate_while_gc_waits(self):
        root, home = self.fresh()
        source = root / "source"
        source.mkdir()
        payload = source / "payload"
        payload.write_bytes(b"shared concurrent blob")
        self.fixture(home, ["lease-publish", source])
        writers = []
        for _ in range(4):
            writer = self.spawn(home, ["put", payload], "cas-object-written")
            base.checkpoint(home, writer, "cas-object-written")
            writers.append(writer)
        gc = self.spawn(home, ["gc"])
        self.signal(home, gc, "gc-blocked")
        self.resume(home)
        hashes = [json.loads(self.finish(writer))["hash"] for writer in writers]
        self.finish(gc)
        self.assertEqual(len(set(hashes)), 1)
        self.assertEqual(self.fixture(home, ["verify"]).strip(), b"1")

    def test_gc_crash_unblocks_writer_and_preserves_installed_roots(self):
        for stage in ("cas-gc-locked", "cas-gc-object-removed"):
            with self.subTest(stage=stage):
                root, home = self.fresh()
                package = root / "package"
                base.package(package, tool="com.example.kept")
                base.cli(home, ["install", str(package)])
                orphan = root / "orphan"
                orphan.write_bytes(b"unreferenced")
                self.fixture(home, ["put", orphan])
                gc = self.spawn(home, ["gc"], stage)
                base.checkpoint(home, gc, stage)
                writer = self.spawn(home, ["put", orphan])
                self.signal(home, writer, "use-blocked")
                self.reap(gc)
                self.finish(writer)
                self.fixture(home, ["gc"])
                self.verify_installed(home, "com.example.kept")

    def test_install_reference_and_sqlite_commit_windows_are_gc_protected(self):
        for stage in (
            "cas-object-published",
            "cas-root-written",
            "install-published",
            "sqlite-committed",
        ):
            with self.subTest(stage=stage):
                root, home = self.fresh()
                package = root / "package"
                base.package(package, tool="com.example.window")
                installer = self.spawn(home, ["install", package], stage, cli=True)
                base.checkpoint(home, installer, stage)
                gc = self.spawn(home, ["gc"])
                self.signal(home, gc, "gc-blocked")
                self.reap(installer)
                self.finish(gc)
                base.cli(home, ["store", "gc"])
                self.assertEqual(
                    base.sql(home, "SELECT COUNT(*) FROM install_operations"), [(0,)]
                )
                if stage == "sqlite-committed":
                    self.verify_installed(home, "com.example.window")
                else:
                    self.assertEqual(
                        base.sql(home, "SELECT COUNT(*) FROM current_tools"), [(0,)]
                    )
                    self.assertFalse((home / "tools/com.example.window/1.0.0").exists())
                    self.assertFalse(list((home / "store/objects").glob("*/*")))

    def test_two_cli_processes_share_blob_gc_keeps_remaining_tool(self):
        root, home = self.fresh()
        children = []
        for tool in ("com.example.first", "com.example.second"):
            package = root / tool
            base.package(package, tool=tool)
            (package / ("main" + base.SUFFIX)).write_bytes(b"identical shared payload")
            children.append(self.spawn(home, ["install", package], cli=True))
        for child in children:
            self.finish(child)
        first = self.verify_installed(home, "com.example.first")
        second = self.verify_installed(home, "com.example.second")
        hashes = [
            next(
                item["hash"]
                for item in manifest["files"]
                if item["path"] == "main" + base.SUFFIX
            )
            for manifest in (first, second)
        ]
        self.assertEqual(hashes[0], hashes[1])
        self.assertEqual(len(list((home / "store/objects").glob("*/" + hashes[0]))), 1)
        base.cli(home, ["uninstall", "com.example.first"])
        base.cli(home, ["store", "gc"])
        self.verify_installed(home, "com.example.second")
        base.cli(home, ["uninstall", "com.example.second"])
        base.cli(home, ["store", "gc"])
        self.assertFalse(list((home / "store/objects").glob("*/*")))

    def test_prepared_uninstall_rename_window_is_gc_protected_and_recovers(self):
        root, home = self.fresh()
        package = root / "package"
        base.package(package, tool="com.example.uninstall")
        base.cli(home, ["install", str(package)])
        child = self.spawn(
            home, ["uninstall", "com.example.uninstall"], "uninstall-staged", cli=True
        )
        base.checkpoint(home, child, "uninstall-staged")
        gc = self.spawn(home, ["gc"])
        self.signal(home, gc, "gc-blocked")
        self.reap(child)
        self.finish(gc)
        base.cli(home, ["store", "gc"])
        self.verify_installed(home, "com.example.uninstall")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    unittest.main(verbosity=2)
