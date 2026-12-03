---
name: hub-tool-integration
description: 将本地工具、脚本、GUI 程序或外部项目接入 HUB 工具调度系统，统一落位到 <HUB_HOME>/repos/<tool_id> 开发仓库目录，遵循 userdata/cache 的 dev/release 隔离规范与 HUB_TOOL_BIN 固定入口规范，并完成自测验证。当用户要求把项目接入 HUB、新建 HUB 工具或联调开发态工具时使用。
---

# HUB 工具接入规范 (`hub-tool-integration`)

## 适用场景

将任意现有脚本/工程或新建工具接入当前本机 **HUB**，使其在「开发态 (`dev`)」下可直接被 HUB 调度、在桌面端「应用」中展示调用，并为后续按 `hub-tool-publish` 规范发版做好准备。

---

## 1. `<HUB_HOME>` 四目录与环境隔离铁律

HUB 对所有工具实施统一的四目录物理隔离（默认 `<HUB_HOME>` 为用户主目录下的 `.hub`，若环境变量设置了 `HUB_HOME` 则以其为准）：

| 目录 | 路径格式 | 用途与铁律 |
|---|---|---|
| **开发仓库目录** | `<HUB_HOME>/repos/<tool_id>/` | **唯一源码托管目录**。新建或迁入项目必须直接落在此目录，禁止在外部零散目录保留软链。 |
| **发布版本存档目录** | `<HUB_HOME>/releases/<tool_id>/<version>/` | 存放各正式版本只读文件及 `releases/<tool_id>/current` 目录联接；开发期不要直接手动改写此目录。 |
| **工具统一缓存目录** | `<HUB_HOME>/cache/tools/<tool_id>/{dev,release}/` | 运行时由 `HUB_TOOL_CACHE_DIR` 注入（子进程 `TMP`/`TEMP` 自动指向其下 `tmp/`）；必须可随时被清空重建。 |
| **工具用户数据目录** | `<HUB_HOME>/userdata/<tool_id>/{dev,release}/` | 运行时由 `HUB_TOOL_DATA_DIR` 注入；**默认严格拆分 `dev` 与 `release`**，防止开发阶段测试数据污染正式版用户数据。 |

### 外部固定入口铁律（右键菜单 / 快捷方式 / 文件关联）

若工具需要向操作系统注册右键菜单、开机项、快捷方式或文件关联，**严禁写死带版本号的物理路径**，必须统一读取环境变量 `HUB_TOOL_BIN`（即 `<HUB_HOME>/bin/<tool_id>.exe` 固定启动壳）：
- 升级版本时无需重新改写注册表，同时不会因旧进程残留占用而阻塞更新；
- 从系统右键直接唤起时，启动壳会自动注入当前激活态（`release` 或 `dev`）对应的 `HUB_TOOL_DATA_DIR` 与 `HUB_TOOL_CACHE_DIR`。

---

## 2. 标准接入步骤

### 第 1 步：确定 `tool_id` 与运行模式

1. 采用反向域名命名 `tool_id`（仅含小写字母、数字、点、连字符，如 `com.example.asset-packer`）。
2. 按工具形态选择 `runtime.kind`（`python` | `node` | `exe`）与 `runtime.mode`：
   - `oneshot`：命令行脚本、单次批处理任务（每次调用拉起，返回结果后退出）。
   - `daemon`：常驻服务或 GUI 工具（首次调用拉起，后续复用连接，空闲超时回收）。**GUI 桌面工具必须额外提供一个名为 `open` 的能力（输入 Schema 允许 `{}` 空对象入参），调用 `open` 时拉起或置顶主窗口，以便用户在 HUB「应用」中单击工具卡片即可直接打开界面**。
   - `attached`：在外部宿主（如 DCC 软件）内启动后主动读取 `<HUB_HOME>/run/endpoint.json` 连接 HUB。

### 第 2 步：在 `<HUB_HOME>/repos/<tool_id>` 建立或迁入仓库

- **全新工具**：直接用脚手架生成到 `repos/<tool_id>`：
  ```sh
  hub init tool --runtime python --mode oneshot "<HUB_HOME>/repos/<tool_id>"
  ```
- **已有外部项目**：将项目源码复制或克隆至 `<HUB_HOME>/repos/<tool_id>/`，在根目录创建定制的矢量图标 `icon.svg`（`64x64` 圆角清晰语义图标）、`hub.tool.toml`（声明 `icon = "icon.svg"`）并在 `schemas/` 下编写输入输出 JSON Schema（所有包内相对路径必须使用 `/` 正斜线）：
  ```toml
  [tool]
  id = "com.example.my-tool"
  name = "工具显示名称"
  version = "0.1.0"
  description = "一句话说明工具用途"
  platforms = ["windows", "macos"]
  category = "实用工具"
  icon = "icon.svg"        # 必填规范：为每个工具生成贴合其功能的 64x64 矢量图标

  [runtime]
  kind = "python"          # python | node | exe
  entry = "main.py"        # 相对入口路径（正斜线 /）
  mode = "oneshot"         # oneshot | daemon | attached
  transport = "tcp"        # tcp（默认）| stdio
  python = ">=3.9"         # kind = "python" 时必填

  [[provides]]
  name = "run"             # 完整能力 ID 为 com.example.my-tool.run
  description = "说明该能力的输入与作用"
  input = "schemas/run.input.json"
  output = "schemas/run.output.json"
  streaming = false
  timeout_ms = 60000
  ```

### 第 3 步：实现业务接入与数据/缓存目录读写

1. **读写路径规范**：
   - 用户配置、数据库、持久状态文件必须写入 `os.environ["HUB_TOOL_DATA_DIR"]`（开发态自动落在 `userdata/<tool_id>/dev/`，正式版自动落在 `userdata/<tool_id>/release/`）。
   - 下载缓存、缩略图、模型中间文件必须写入 `os.environ["HUB_TOOL_CACHE_DIR"]`。
   - 禁止在工具代码目录（`current` / `repos`）内写运行时可变数据文件（发布态目录视为只读）。
2. **协议握手（UTF-8 单行 JSON-RPC 2.0，`\n` 分帧）**：
   - 从环境变量读取 `HUB_ENDPOINT`（`host:port`）、`HUB_TOKEN`、`HUB_TOOL_ID`；
   - 建立 TCP 连接后依次发送 `hub.hello` 与 `hub.register`；
   - 收到 `tool.invoke` 后读取 `params.input` 执行逻辑，返回 `{"jsonrpc":"2.0","id":req_id,"result":{"output":{...}}}`（结果必须包在 `result.output` 内且符合 `output` Schema）；
   - 可随时发送单向通知 `$/progress` 与 `$/log`；收到 `tool.shutdown` 或 `oneshot` 单次调用完成后正常退出。

零依赖 Python 接入模板（`main.py`）：

```python
import json
import os
from pathlib import Path
import socket


def send(stream, payload):
    stream.write(json.dumps(payload, ensure_ascii=False) + "\n")
    stream.flush()


def handle_run(input_data):
    data_dir = Path(os.environ["HUB_TOOL_DATA_DIR"])
    cache_dir = Path(os.environ["HUB_TOOL_CACHE_DIR"])
    data_dir.mkdir(parents=True, exist_ok=True)
    cache_dir.mkdir(parents=True, exist_ok=True)
    # TODO: 调用真实业务逻辑，持久化数据写入 data_dir，临时缓存写入 cache_dir
    return {"text": input_data.get("text", "")}


def main():
    host, port = os.environ["HUB_ENDPOINT"].rsplit(":", 1)
    token = os.environ["HUB_TOKEN"]
    tool_id = os.environ["HUB_TOOL_ID"]
    is_oneshot = os.environ.get("HUB_MODE", "oneshot") == "oneshot"

    with socket.create_connection((host, int(port)), timeout=30) as sock:
        sock.settimeout(None)
        stream = sock.makefile("rw", encoding="utf-8", newline="\n")
        send(stream, {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "hub.hello",
            "params": {"token": token, "tool_id": tool_id, "version": {"major": 1, "minor": 0}},
        })
        hello = json.loads(stream.readline())
        if "error" in hello:
            raise RuntimeError(hello["error"])

        send(stream, {
            "jsonrpc": "2.0",
            "id": 2,
            "method": "hub.register",
            "params": {"capabilities": [{"name": "run", "description": "执行任务", "streaming": False}]},
        })
        reg = json.loads(stream.readline())
        if "error" in reg:
            raise RuntimeError(reg["error"])

        for line in stream:
            if not line.strip():
                continue
            msg = json.loads(line)
            method = msg.get("method")
            req_id = msg.get("id")
            if method == "tool.invoke":
                try:
                    output = handle_run(msg["params"].get("input", {}))
                    send(stream, {"jsonrpc": "2.0", "id": req_id, "result": {"output": output}})
                except Exception as exc:
                    send(stream, {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32603, "message": str(exc)}})
                if is_oneshot:
                    break
            elif method == "tool.shutdown":
                if req_id is not None:
                    send(stream, {"jsonrpc": "2.0", "id": req_id, "result": {}})
                break


if __name__ == "__main__":
    main()
```

### 第 4 步：登记开发仓库并执行端到端自测

依次运行以下命令，确保退出码全部为 `0`：

```sh
# 1. 校验清单与 JSON Schema
hub dev validate "<HUB_HOME>/repos/<tool_id>"

# 2. 登记到 HUB 开发仓库并生成 bin/<tool_id>.exe 固定启动壳与 dev 数据/缓存目录
hub dev link "<HUB_HOME>/repos/<tool_id>"

# 3. 发起真实调用并核对日志
hub dev call <tool_id>.<capability> --input "{\"text\":\"hello\"}"
hub logs <tool_id>
```

成功标准：
- `hub dev validate` 输出清单校验通过（退出码 `0`）；
- `hub dev call` 返回符合 `output` Schema 的 JSON 结果（退出码 `0`）；
- 开发期产生的数据仅落在 `<HUB_HOME>/userdata/<tool_id>/dev/`，未污染 `release/`。

需要将该工具打包发布到 `<HUB_HOME>/releases/<tool_id>/<version>/` 时，请继续阅读同目录下的 `../hub-tool-publish/SKILL.md`。
