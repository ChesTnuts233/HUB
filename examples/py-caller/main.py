"""调用 py-oneshot 示例能力并打印进度的 Python 工具。"""
from hub_sdk import HubClient


hub = HubClient().connect()
try:
    result = hub.call(
        "com.example.py-oneshot.echo",
        {"text": "来自 Python caller"},
        progress=lambda value, message: print(f"{value:.0%} {message or ''}"),
    )
    print(result["text"])
finally:
    hub.close()
