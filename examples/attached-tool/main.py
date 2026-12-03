"""通用 attached 模式示例；由外部进程启动，不依赖具体宿主。"""
from hub_sdk import HubClient


hub = HubClient(reconnect=True)
hub.add_capability("ping", lambda _payload, _context: {"pong": True})
hub.connect()
hub.serve_forever()
