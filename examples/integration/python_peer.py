"""C12：外部启动的 attached Python provider/caller，使用真实 SDK。"""
import os
import threading
import time

from hub_sdk import HubClient, HubError


def main():
    client = HubClient(reconnect=True)
    last_event = {}

    def echo(payload, context):
        context.progress(0.25, "python-started")
        context.log("info", "python-c12-log")
        if payload.get("mode") == "error":
            raise HubError(-32602, "python expected failure", {"origin": "python"})
        if payload.get("mode") == "slow":
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline:
                if context.is_cancelled():
                    client.publish_event(
                        "c12.cancelled",
                        {"origin": "python", "probe": payload["probe"]},
                    )
                    context.raise_if_cancelled()
                time.sleep(0.005)
            raise HubError(-32603, "cancellation was not delivered")
        context.progress(1, "python-finished")
        return {"origin": "python", "probe": payload["probe"]}

    def exercise(payload, _context):
        case = payload["case"]
        progress, logs = [], []
        cancel = threading.Event()

        def observed(value, message):
            progress.append([value, message])
            if case == "cancel":
                cancel.set()

        request = dict(payload, mode="slow" if case in ("cancel", "timeout") else case)
        try:
            output = client.call(
                "com.example.c12-rust.echo",
                request,
                timeout=0.4 if case == "timeout" else 4,
                cancellation=cancel,
                progress=observed,
                log=logs.append,
            )
            result = {"code": 0, "output": output}
        except HubError as error:
            result = {"code": error.code, "data": error.data}
        return dict(result, caller="python", progress=len(progress), logs=len(logs))

    def state(_payload, _context):
        return {"pid": os.getpid(), "session": client.session_id, "event": last_event}

    def emit(payload, _context):
        client.publish_event("c12.relay", payload)
        return {"published": True}

    for name, handler in (
        ("echo", echo),
        ("exercise", exercise),
        ("state", state),
        ("emit", emit),
    ):
        client.add_capability(
            name, handler, description="C12 SDK integration", streaming=True
        )
    client.connect()

    def event(data):
        last_event.clear()
        last_event.update(data)

    client.subscribe_event("c12.relay", event)
    client.serve_forever()


if __name__ == "__main__":
    main()
