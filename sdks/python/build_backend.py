"""仅使用标准库的 PEP 517 构建后端；无需下载构建依赖。"""
import base64
import csv
import hashlib
import io
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DIST = "hub_sdk-0.1.0.dist-info"
METADATA = (
    "Metadata-Version: 2.1\nName: hub-sdk\nVersion: 0.1.0\n"
    "Summary: HUB Python SDK\nLicense: MIT\nRequires-Python: >=3.7,<4\n"
    "Provides-Extra: dev\n"
    'Requires-Dist: ruff>=0.0.292,<0.1; extra == "dev"\n'
    'Requires-Dist: pytest>=7.4,<8; extra == "dev"\n'
    'Requires-Dist: build>=0.10,<1; extra == "dev"\n\n'
)
WHEEL = "Wheel-Version: 1.0\nGenerator: hub-stdlib\nRoot-Is-Purelib: true\nTag: py3-none-any\n"


def get_requires_for_build_wheel(config_settings=None):
    return []


def get_requires_for_build_sdist(config_settings=None):
    return []


def prepare_metadata_for_build_wheel(metadata_directory, config_settings=None):
    directory = Path(metadata_directory) / DIST
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "METADATA").write_text(METADATA, encoding="utf-8")
    (directory / "WHEEL").write_text(WHEEL, encoding="utf-8")
    return DIST


def build_wheel(wheel_directory, config_settings=None, metadata_directory=None):
    payload = {
        "hub_sdk/" + path.name: path.read_bytes()
        for path in sorted((ROOT / "src/hub_sdk").glob("*.py"))
    }
    return _write_wheel(wheel_directory, payload)


def get_requires_for_build_editable(config_settings=None):
    return []


def prepare_metadata_for_build_editable(metadata_directory, config_settings=None):
    return prepare_metadata_for_build_wheel(metadata_directory, config_settings)


def build_editable(wheel_directory, config_settings=None, metadata_directory=None):
    return _write_wheel(wheel_directory, {"hub_sdk.pth": (str(ROOT / "src") + "\n").encode()})


def _write_wheel(wheel_directory, payload):
    filename = "hub_sdk-0.1.0-py3-none-any.whl"
    payload[DIST + "/METADATA"] = METADATA.encode()
    payload[DIST + "/WHEEL"] = WHEEL.encode()
    record = io.StringIO(newline="")
    rows = csv.writer(record, lineterminator="\n")
    for name, content in payload.items():
        digest = base64.urlsafe_b64encode(hashlib.sha256(content).digest()).rstrip(b"=").decode()
        rows.writerow((name, "sha256=" + digest, len(content)))
    rows.writerow((DIST + "/RECORD", "", ""))
    payload[DIST + "/RECORD"] = record.getvalue().encode()
    with zipfile.ZipFile(
        str(Path(wheel_directory) / filename), "w", zipfile.ZIP_DEFLATED
    ) as archive:
        for name, content in payload.items():
            info = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, content)
    return filename


def build_sdist(sdist_directory, config_settings=None):
    filename = "hub_sdk-0.1.0.tar.gz"
    with tarfile.open(str(Path(sdist_directory) / filename), "w:gz") as archive:
        paths = [ROOT / "pyproject.toml", ROOT / "build_backend.py", ROOT / "README.md"]
        paths += sorted((ROOT / "src/hub_sdk").glob("*.py"))
        for path in paths:
            archive.add(str(path), arcname="hub_sdk-0.1.0/" + path.relative_to(ROOT).as_posix())
    return filename
