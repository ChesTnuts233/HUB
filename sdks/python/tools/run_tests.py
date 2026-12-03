"""验证包、单文件、wheel 或隔离安装目录，仅写项目 target 临时目录。"""
import argparse
import importlib
import os
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser()
    parser.add_argument("variant", choices=("package", "single-file", "wheel", "installed"))
    parser.add_argument("--wheel")
    parser.add_argument("--site-dir")
    args = parser.parse_args()
    project = Path(__file__).resolve().parents[3]
    sdk = project / "sdks/python"
    target = (project / "target").resolve()
    temporary = target / "test-tmp"
    temporary.mkdir(exist_ok=True)
    sys.dont_write_bytecode = True
    with tempfile.TemporaryDirectory(prefix="06-python-suite-", dir=str(temporary)) as directory:
        home = Path(directory) / "hub-home"
        home.mkdir()
        if os.path.commonpath([str(home.resolve()), str(target)]) != str(target):
            raise SystemExit("HUB_HOME escaped project target")
        os.environ.update(
            HUB_HOME=str(home), TMP=directory, TEMP=directory, PYTHONDONTWRITEBYTECODE="1"
        )
        if args.variant == "installed":
            import_root = Path(args.site_dir).resolve() if args.site_dir else None
            if import_root is None or os.path.commonpath([str(import_root), str(target)]) != str(
                target
            ):
                raise SystemExit("installed site directory must be inside project target")
        elif args.variant == "wheel":
            wheel = Path(args.wheel).resolve() if args.wheel else None
            if wheel is None or os.path.commonpath([str(wheel), str(target)]) != str(target):
                raise SystemExit("wheel must be inside project target")
            installed = Path(directory) / "installed"
            installed.mkdir()
            # wheel 为本地构建产物，仍在解包前逐路径拒绝目录穿越。
            with zipfile.ZipFile(str(wheel)) as archive:
                for member in archive.infolist():
                    destination = (installed / member.filename).resolve()
                    if os.path.commonpath([str(destination), str(installed)]) != str(installed):
                        raise SystemExit("unsafe wheel member")
                archive.extractall(str(installed))
            import_root = installed
        else:
            import_root = sdk / ("src" if args.variant == "package" else "single_file")
        sys.path.insert(0, str(import_root))
        module = importlib.import_module("hub_sdk")
        print("Python: " + sys.version.replace("\n", " "))
        print("Variant: " + args.variant)
        print("SDK loaded from: " + module.__file__)
        print("HUB_HOME: " + str(home))
        sys.stdout.flush()
        suite = unittest.defaultTestLoader.discover(str(sdk / "tests"))
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
