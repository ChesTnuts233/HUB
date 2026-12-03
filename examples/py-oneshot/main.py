"""Python SDK 的单次调用能力提供方示例。"""
from hub_sdk import HubClient


hub = HubClient()


@hub.capability(
    "echo",
    description="返回收到的文本",
    input_schema={"type": "object", "required": ["text"]},
    output_schema={"type": "object", "required": ["text"]},
)
def echo(payload, _context):
    return {"text": payload["text"]}


hub.connect(once=True)
hub.serve_forever(once=True)
