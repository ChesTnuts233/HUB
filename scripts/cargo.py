"""零依赖 Cargo 空间预检入口；不删除、不下载、不自动扫描目录。"""

import argparse
import math
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
GIB = 1024**3


def output_path(arguments):
    """显式环境覆盖按调用者当前目录解析，与 Cargo 一致。"""
    value = os.environ.get("CARGO_TARGET_DIR", ROOT / "target/c04-target")
    for index, argument in enumerate(arguments):
        if argument == "--":
            break
        if argument == "--target-dir" and index + 1 < len(arguments):
            value = arguments[index + 1]
        elif argument.startswith("--target-dir="):
            value = argument.split("=", 1)[1]
    return Path(value).resolve()


def threshold(value):
    number = float(value)
    if not math.isfinite(number) or number < 0:
        raise ValueError("空间阈值必须是非负有限 GiB 数值")
    return number


def check_space(target, minimum, warning):
    if warning < minimum:
        raise ValueError("警告阈值不能低于阻止阈值")
    # 不为检查创建目录：沿目标路径找已有祖先，查询实际输出盘。
    existing = target
    while not existing.exists():
        existing = existing.parent
    free = shutil.disk_usage(str(existing)).free
    print(
        "target={} free_bytes={} free_GiB={:.3f} min_GiB={} warn_GiB={}".format(
            target, free, free / GIB, minimum, warning
        ),
        flush=True,
    )
    if free < minimum * GIB:
        print("空间不足，未启动 Cargo（退出码 3）；本入口不会自动清理。", flush=True)
        return 3
    if free < warning * GIB:
        print("警告：请仅串行运行定向 gate，避免全量重编译。", flush=True)
    return 0


def inventory():
    """仅显式请求时扫描两个长期根，跳过链接和 reparse 子树。"""
    for name in ("c04-target", "reviewer-target"):
        root = ROOT / "target" / name
        ancestors = [ROOT, ROOT / "target"]
        if any(
            path.is_symlink()
            or (
                path.exists() and getattr(path.lstat(), "st_file_attributes", 0) & 0x400
            )
            for path in ancestors
        ):
            print("跳过链接祖先：{}".format(root), flush=True)
            continue
        pending = [root]
        total = skipped = 0
        while pending:
            path = pending.pop()
            try:
                info = path.lstat()
            except FileNotFoundError:
                continue
            if (
                stat.S_ISLNK(info.st_mode)
                or getattr(info, "st_file_attributes", 0) & 0x400
            ):
                skipped += 1
            elif stat.S_ISDIR(info.st_mode):
                with os.scandir(str(path)) as entries:
                    pending.extend(Path(entry.path) for entry in entries)
            elif stat.S_ISREG(info.st_mode):
                total += info.st_size
        print(
            "{} logical_bytes={} logical_GiB={:.3f} skipped_links={}".format(
                root, total, total / GIB, skipped
            ),
            flush=True,
        )
    print("逻辑 Length 为嵌套文件合计，不保证实际可释放物理空间。", flush=True)


def main(argv=None):
    arguments = list(sys.argv[1:] if argv is None else argv)
    try:
        minimum = threshold(os.environ.get("HUB_BUILD_MIN_FREE_GIB", "4"))
        warning = threshold(os.environ.get("HUB_BUILD_WARN_FREE_GIB", "8"))
        inspect_only = arguments[:1] == ["--check-space"]
        scan = False
        if inspect_only:
            parser = argparse.ArgumentParser(description=__doc__)
            parser.add_argument("--check-space", action="store_true")
            parser.add_argument("--min-free-gib", type=threshold, default=minimum)
            parser.add_argument("--warn-free-gib", type=threshold, default=warning)
            parser.add_argument("--inventory", action="store_true")
            options = parser.parse_args(arguments)
            minimum, warning, scan = (
                options.min_free_gib,
                options.warn_free_gib,
                options.inventory,
            )
        elif not arguments:
            print(
                "用法：python -I -B scripts/cargo.py <Cargo 参数>"
                " | --check-space [--inventory]"
            )
            return 2
        target = output_path([] if inspect_only else arguments)
        result = check_space(target, minimum, warning)
        if scan:
            inventory()
        if inspect_only or result:
            return result
        environment = dict(os.environ)
        environment["CARGO_TARGET_DIR"] = str(target)
        defaults = {
            "CARGO_HOME": ROOT / "target/cargo-home",
            "TMP": ROOT / "target/test-tmp",
            "TEMP": ROOT / "target/test-tmp",
            "HUB_HOME": ROOT / "target/build-home",
        }
        for key, path in defaults.items():
            # 临时目录不继承系统用户 TEMP；自定义 HUB_HOME/CARGO_HOME 仍可显式指定。
            if key in ("TMP", "TEMP"):
                environment[key] = str(path)
            else:
                environment.setdefault(key, str(path))
            Path(environment[key]).mkdir(parents=True, exist_ok=True)
        print("cargo " + subprocess.list2cmdline(arguments), flush=True)
        return subprocess.call(["cargo"] + arguments, env=environment)
    except (OSError, ValueError) as error:
        print("构建入口失败：{}".format(error), file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
