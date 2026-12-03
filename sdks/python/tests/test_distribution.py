"""验证零依赖构建、wheel 导入与 Python 3.7 语法。"""
import ast
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path


class DistributionTests(unittest.TestCase):
    def test_build_backend_requires_no_packages_and_wheel_imports(self):
        root = Path(__file__).resolve().parents[1]
        spec = importlib.util.spec_from_file_location(
            "hub_build_backend", str(root / "build_backend.py")
        )
        backend = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(backend)
        self.assertEqual(backend.get_requires_for_build_wheel(), [])
        target = root.parents[1] / "target"
        with tempfile.TemporaryDirectory(
            prefix="06-wheel-", dir=str(target / "test-tmp")
        ) as directory:
            filename = backend.build_wheel(directory)
            wheel = Path(directory) / filename
            with zipfile.ZipFile(str(wheel)) as archive:
                metadata = archive.read("hub_sdk-0.1.0.dist-info/METADATA").decode()
                requirements = [
                    line for line in metadata.splitlines() if line.startswith("Requires-Dist")
                ]
                self.assertTrue(all("extra ==" in line for line in requirements))
                self.assertIn("Requires-Python: >=3.7,<4", metadata)
            hub_home = Path(directory) / "hub-home"
            hub_home.mkdir()
            # 每次 spawn 前验证隔离目录，子进程仅由 subprocess.run 持有并限时回收。
            self.assertEqual(
                os.path.commonpath([str(hub_home.resolve()), str(target.resolve())]),
                str(target.resolve()),
            )
            environment = dict(
                os.environ,
                HUB_HOME=str(hub_home),
                TMP=str(hub_home),
                TEMP=str(hub_home),
                PYTHONDONTWRITEBYTECODE="1",
            )
            code = (
                "import sys; sys.path.insert(0, "
                + repr(str(wheel))
                + "); import hub_sdk; print(hub_sdk.__version__); "
                "print(hub_sdk.ProtocolVersion(major=1,minor=0).to_wire())"
            )
            result = subprocess.run(
                [sys.executable, "-I", "-B", "-c", code],
                env=environment,
                capture_output=True,
                timeout=5,
                check=True,
            )
            self.assertIn(b"0.1.0", result.stdout)
            self.assertIn(b"major", result.stdout)

    def test_generated_types_follow_schema(self):
        from hub_sdk import HelloParams, ProtocolVersion

        value = HelloParams(
            token="token", tool_id="com.example.py", version=ProtocolVersion(major=1, minor=0)
        ).to_wire()
        schema_path = (
            Path(__file__).resolve().parents[3]
            / "crates/hub-protocol/schemas/hello-params.schema.json"
        )
        schema = json.loads(schema_path.read_text(encoding="utf-8"))
        self.assertEqual(set(value), set(schema["required"]))
        self.assertEqual(value["version"], {"major": 1, "minor": 0})

    def test_all_distributed_sources_parse(self):
        root = Path(__file__).resolve().parents[1]
        sources = list((root / "src/hub_sdk").glob("*.py")) + [
            root / "single_file/hub_sdk.py",
            root / "build_backend.py",
        ]
        for path in sources:
            ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
