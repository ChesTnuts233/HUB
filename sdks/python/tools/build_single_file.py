"""确定性合并 SDK 与生成类型，产出无相对导入的单文件。"""
import argparse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    generated = (ROOT / "src/hub_sdk/protocol_generated.py").read_text(encoding="utf-8")
    client = (ROOT / "src/hub_sdk/__init__.py").read_text(encoding="utf-8")
    client = client.replace("from .protocol_generated import HelloParams, ProtocolVersion\n", "")
    content = (
        "# HUB Python SDK 单文件分发；MIT。由 tools/build_single_file.py 生成。\n"
        + generated
        + "\n"
        + client
    )
    destination = ROOT / "single_file/hub_sdk.py"
    if args.check:
        if not destination.exists() or destination.read_text(encoding="utf-8") != content:
            raise SystemExit("single-file SDK is stale")
    else:
        destination.parent.mkdir(exist_ok=True)
        destination.write_text(content, encoding="utf-8")
    print(destination)


if __name__ == "__main__":
    main()
