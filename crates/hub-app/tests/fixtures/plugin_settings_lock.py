"""只锁定本轮 target 夹具数据库；为真实退出屏障回归提供可控提交阻塞。"""
import os
from pathlib import Path
import sqlite3
import sys
import threading

watchdog = threading.Timer(15, lambda: os._exit(2))
watchdog.start()
try:
    with sqlite3.connect(sys.argv[1], timeout=3) as connection:
        connection.execute("BEGIN IMMEDIATE")
        Path(sys.argv[2]).write_text("locked", encoding="utf-8")
        if sys.stdin.buffer.read(1) != b"x":
            raise RuntimeError("fixture release channel closed")
        connection.rollback()
finally:
    watchdog.cancel()
