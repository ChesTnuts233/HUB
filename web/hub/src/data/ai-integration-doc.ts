import type { Language } from "../i18n.js";

export interface AiIntegrationDocOptions {
  language: Language;
  hubHome?: string;
}

export interface AiPublishDocOptions {
  language: Language;
  hubHome?: string;
  toolId: string;
  currentVersion?: string;
}

/**
 * 生成可直接发送给 AI Agent 的《HUB 工具自动接入文档》。
 */
export function buildAiToolIntegrationDoc({
  language,
  hubHome,
}: AiIntegrationDocOptions): string {
  const resolvedHome =
    hubHome?.trim() ||
    (language === "zh"
      ? "默认 ~/.hub（Windows 为 %USERPROFILE%\\.hub）"
      : "default ~/.hub (%USERPROFILE%\\.hub on Windows)");
  const skillRoot = hubHome?.trim()
    ? `${hubHome.trim().replaceAll("\\", "/")}/skills`
    : "~/.hub/skills";

  if (language === "en") {
    return `# HUB Tool AI Integration Guide

Please integrate my current tool/project into **HUB** automatically by following the exact specification and verification workflow below.
If you have local file read access, read \`${skillRoot}/hub-tool-integration/SKILL.md\` first for the complete reference.

## 0. Environment & Unified 4-Directory Layout
- **Active \`HUB_HOME\`**: \`${resolvedHome}\`
  ${hubHome?.trim() ? `- When running \`hub\` commands, set \`HUB_HOME="${hubHome.trim()}"\` so the tool links directly into this HUB instance.` : "- Keep `HUB_HOME` unset to use the default user directory unless specified otherwise."}
- **Unified Storage Boundaries** (strictly respect these — never write mutable state into the package directory):
  1. **Development Repo**: \`<HUB_HOME>/repos/<tool.id>/\` (all source repos live here; \`hub dev link <external-dir>\` imports external folders into \`repos/<tool.id>/\`).
  2. **Release Archives**: \`<HUB_HOME>/releases/<tool.id>/<version>/\` + atomic \`current\` Junction (read-only CAS-deduplicated releases).
  3. **User Data (\`HUB_TOOL_DATA_DIR\`)**: \`<HUB_HOME>/userdata/<tool.id>/{release,dev}/\` — automatically split between \`release\` and \`dev\` so dev testing never pollutes production user data!
  4. **Tool Cache (\`HUB_TOOL_CACHE_DIR\`)**: \`<HUB_HOME>/cache/tools/<tool.id>/{release,dev}/\` (and \`TMP\`/\`TEMP\` redirected to \`.../tmp/\`) — safe to clear anytime.
  5. **Fixed External Entry (\`HUB_TOOL_BIN\`)**: \`<HUB_HOME>/bin/<tool.id>.exe\` — use ONLY \`os.environ["HUB_TOOL_BIN"]\` (never \`sys.executable\` or versioned \`releases/<id>/<ver>/\` paths) when registering OS context menus, shortcuts, or file associations!

## 1. Choose Runtime & Launch Mode
Inspect the target project first and pick the matching configuration:
- \`runtime.kind\`: \`"python"\` | \`"node"\` | \`"exe"\`
- \`runtime.mode\`:
  - \`"oneshot"\`: CLI scripts or single-execution tasks (spawned per call, exits when finished).
  - \`"daemon"\`: Long-running services or GUI apps (spawned on first call, reused across calls). **GUI apps MUST expose an \`open\` capability accepting \`{}\` empty input that opens/focuses the main window so clicking the tool card in HUB launches the UI directly.**
  - \`"attached"\`: Plugins started inside an external host that actively connect to HUB via \`<HUB_HOME>/run/endpoint.json\`.

## 2. Create Manifest (\`hub.tool.toml\`), Tool Icon (\`icon.svg\`) & JSON Schemas
For a brand-new folder, scaffold with:
\`\`\`sh
hub init tool --runtime python --mode oneshot <tool-dir>
\`\`\`
For an existing codebase, design a crisp, semantic \`64x64\` vector icon at \`icon.svg\`, place \`hub.tool.toml\` at the tool root (setting \`icon = "icon.svg"\`), and put JSON Schema files under \`schemas/\`:

\`\`\`toml
[tool]
id = "com.example.my-tool"         # Reverse-domain ID (letters, digits, dots, hyphens)
name = "My Tool"
version = "0.1.0"                  # Valid SemVer
description = "Describe what this tool does"
platforms = ["windows", "macos"]
category = "utility"
icon = "icon.svg"                  # Required: generate a custom 64x64 SVG icon for this tool

[runtime]
kind = "python"                    # python | node | exe
entry = "main.py"                  # Relative path inside package using forward slashes (/)
mode = "oneshot"                   # oneshot | daemon | attached
transport = "tcp"                  # tcp (default) | stdio
python = ">=3.9"                   # Required when kind = "python"

[[provides]]
name = "run"                       # Full capability ID: com.example.my-tool.run
description = "Execute the main action"
input = "schemas/run.input.json"
output = "schemas/run.output.json"
streaming = false
timeout_ms = 60000
\`\`\`

Example \`schemas/run.input.json\` & \`schemas/run.output.json\` (Draft-07 JSON Schema):
\`\`\`json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["text"],
  "properties": {
    "text": { "type": "string" }
  }
}
\`\`\`

## 3. Implement the HUB JSON-RPC 2.0 Entrypoint
If \`hub_sdk\` is available in Python, use \`from hub_sdk import HubClient\`. Otherwise, HUB uses a zero-dependency **UTF-8 newline-delimited JSON-RPC 2.0** TCP protocol:
1. Read \`HUB_ENDPOINT\` (\`host:port\`), \`HUB_TOKEN\`, and \`HUB_TOOL_ID\` from environment variables (or read \`<HUB_HOME>/run/endpoint.json\` for \`attached\` mode).
2. Open a TCP connection to \`HUB_ENDPOINT\` and send \`hub.hello\`:
   \`{"jsonrpc":"2.0","id":1,"method":"hub.hello","params":{"token":HUB_TOKEN,"tool_id":HUB_TOOL_ID,"version":{"major":1,"minor":0}}}\`
3. Register provided capabilities via \`hub.register\`:
   \`{"jsonrpc":"2.0","id":2,"method":"hub.register","params":{"capabilities":[{"name":"run","description":"Execute the main action","streaming":false}]}}\`
4. Handle incoming requests:
   - \`tool.invoke\`: \`params\` has \`{"capability":"<tool.id>.run","input":{...}}\`. Run business logic and reply \`{"jsonrpc":"2.0","id":req_id,"result":{"output":{...}}}\`. (For \`oneshot\`, exit cleanly after replying or on \`tool.shutdown\`).
   - Optional notifications to HUB: \`$/progress\` (\`{"progress":0.5,"message":"working"}\`) and \`$/log\` (\`{"level":"info","message":"..."}\`).

Minimal zero-dependency Python template (\`main.py\`):
\`\`\`python
import json, os, socket, sys

def send(sock_file, payload):
    sock_file.write(json.dumps(payload, ensure_ascii=False) + "\\n")
    sock_file.flush()

def handle_run(data):
    # TODO: wire your actual tool function here
    return {"text": data.get("text", "")}

def main():
    host, port = os.environ["HUB_ENDPOINT"].rsplit(":", 1)
    token = os.environ["HUB_TOKEN"]
    tool_id = os.environ["HUB_TOOL_ID"]
    oneshot = os.environ.get("HUB_MODE", "oneshot") == "oneshot"

    with socket.create_connection((host, int(port)), timeout=30) as sock:
        sock.settimeout(None)
        f = sock.makefile("rw", encoding="utf-8", newline="\\n")
        send(f, {"jsonrpc": "2.0", "id": 1, "method": "hub.hello", "params": {"token": token, "tool_id": tool_id, "version": {"major": 1, "minor": 0}}})
        hello = json.loads(f.readline())
        if "error" in hello:
            raise RuntimeError(hello["error"])

        send(f, {"jsonrpc": "2.0", "id": 2, "method": "hub.register", "params": {"capabilities": [{"name": "run", "description": "Execute action", "streaming": False}]}})
        reg = json.loads(f.readline())
        if "error" in reg:
            raise RuntimeError(reg["error"])

        for line in f:
            if not line.strip():
                continue
            msg = json.loads(line)
            method = msg.get("method")
            req_id = msg.get("id")
            if method == "tool.invoke":
                try:
                    out = handle_run(msg["params"].get("input", {}))
                    send(f, {"jsonrpc": "2.0", "id": req_id, "result": {"output": out}})
                except Exception as exc:
                    send(f, {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32603, "message": str(exc)}})
                if oneshot:
                    break
            elif method == "tool.shutdown":
                if req_id is not None:
                    send(f, {"jsonrpc": "2.0", "id": req_id, "result": {}})
                break

if __name__ == "__main__":
    main()
\`\`\`

## 4. Validate, Link/Install & Self-Test
Run these commands in order and fix any reported issues until all pass with exit code 0:
\`\`\`sh
# 1. Validate manifest and JSON Schemas
hub dev validate <tool-dir>

# 2. Link for local development (or use \`hub install <tool-dir>\` for CAS package install)
hub dev link <tool-dir>

# 3. Verify end-to-end invocation and inspect logs
hub dev call <tool.id>.<capability> --input "{\\"text\\":\\"hello\\"}"
hub logs <tool.id>
\`\`\`
Once verified, tell me to click the **Refresh** button at the top-left of the HUB window.
`;
  }

  return `# HUB 工具 AI 自动接入文档

请作为 AI Agent 帮我将当前项目/脚本自动接入到 **HUB 工具调度系统** 中，严格按以下规范生成配置与接入代码，并在完成后自行执行校验与联调命令直到通过。
（如具备本地文件读取能力，请优先阅读 \`${skillRoot}/hub-tool-integration/SKILL.md\`，发版规范参见 \`${skillRoot}/hub-tool-publish/SKILL.md\`。）

## 0. 当前 HUB 环境与四目录隔离规范
- **当前 \`HUB_HOME\` 目录**：\`${resolvedHome}\`
  ${hubHome?.trim() ? `- 执行 \`hub\` 命令时请确保环境变量 \`HUB_HOME="${hubHome.trim()}"\`，这样接入完成后可直接呈现在当前打开的 HUB 窗口中。` : "- 若未单独覆盖环境变量，`hub` 默认使用用户主目录下的 `.hub`。"}
- **统一存储边界（工具代码必须遵守，严禁向程序包目录写入可变文件）**：
  1. **开发仓库目录**：\`<HUB_HOME>/repos/<tool.id>/\`（新建工具请直接创建在此处；对外部已有目录执行 \`hub dev link <外部目录>\` 会自动托管导入到 \`repos/<tool.id>/\`）。
  2. **发布存档目录**：\`<HUB_HOME>/releases/<tool.id>/<version>/\` 及 \`current\` 原子目录联接（只读 CAS 硬链接去重存档）。
  3. **用户数据目录（\`HUB_TOOL_DATA_DIR\`）**：\`<HUB_HOME>/userdata/<tool.id>/{release,dev}/\` —— 默认严格隔离 \`release\` 与 \`dev\` 数据，防止开发调试污染正式用户数据！所有配置、数据库、历史记录必须读写 \`os.environ["HUB_TOOL_DATA_DIR"]\`。
  4. **统一缓存目录（\`HUB_TOOL_CACHE_DIR\`）**：\`<HUB_HOME>/cache/tools/<tool.id>/{release,dev}/\`（且 \`TMP\`/\`TEMP\` 已指向其 \`tmp/\` 子目录），随时可被一键清空并自动重建。
  5. **固定外部启动入口（\`HUB_TOOL_BIN\`）**：\`<HUB_HOME>/bin/<tool.id>.exe\` —— 若工具需要注册系统右键菜单、桌面快捷方式或文件关联，**必须且只能**绑定 \`os.environ["HUB_TOOL_BIN"]\`（严禁绑定带版本号的 \`releases/<id>/<ver>/xxx.exe\`），这样后续无锁升级或切换开发态/发布版都永久有效！

## 1. 判断工具形态并选择运行模式
先阅读目标工具代码，按形态选择 \`runtime.kind\` 与 \`runtime.mode\`：
- \`runtime.kind\`：\`"python"\` | \`"node"\` | \`"exe"\`
- \`runtime.mode\`：
  - \`"oneshot"\`：命令行脚本、单次批处理工具（每次调用拉起进程，返回结果后退出）。
  - \`"daemon"\`：常驻服务、GUI 工具（首次调用拉起，后续复用进程，空闲超时自动回收）。**注意：凡是有窗口界面的 GUI 工具，必须提供一个名为 \`"open"\` 且支持 \`{}\` 空对象入参的能力用于显示并聚焦主窗口，这样用户在 HUB「应用」中单击卡片即可直接打开工具界面！**
  - \`"attached"\`：在外部宿主软件内启动的插件（启动后主动读取 \`<HUB_HOME>/run/endpoint.json\` 连接 HUB）。

## 2. 创建工具图标 \`icon.svg\`、清单 \`hub.tool.toml\` 与输入输出 Schema
若是空目录新建工具，可直接运行脚手架（会自动生成默认 \`icon.svg\`，请将其替换为贴合业务的矢量图标）：
\`\`\`sh
hub init tool --runtime python --mode oneshot <工具目录>
\`\`\`
若是接入已有项目，请在工具根目录专门绘制一个贴合工具语义的 \`64x64\` 矢量图标 \`icon.svg\`，并创建 \`hub.tool.toml\`（声明 \`icon = "icon.svg"\`）及 \`schemas/\` 目录下的 JSON Schema 文件（注意：包内相对路径必须使用正斜线 \`/\`，不可含 \`..\` 或盘符）：

\`\`\`toml
[tool]
id = "com.example.my-tool"         # 必填：反向域名唯一 ID（仅含字母、数字、点、连字符）
name = "工具显示名称"
version = "0.1.0"                  # 必填：完整 SemVer 版本号
description = "一句话说明工具用途"
platforms = ["windows", "macos"]
category = "实用工具"
icon = "icon.svg"                  # 必填：每个接入工具都应包含专属图标文件

[runtime]
kind = "python"                    # python | node | exe
entry = "main.py"                  # 包内相对入口路径（使用 / 分隔）
mode = "oneshot"                   # oneshot | daemon | attached
transport = "tcp"                  # tcp（默认）| stdio
python = ">=3.9"                   # kind = "python" 时必填

[[provides]]
name = "run"                       # 完整能力名为 <tool.id>.run
description = "说明该能力的输入与作用"
input = "schemas/run.input.json"
output = "schemas/run.output.json"
streaming = false
timeout_ms = 60000
\`\`\`

\`schemas/run.input.json\` 与 \`schemas/run.output.json\` 示例（标准 JSON Schema）：
\`\`\`json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["text"],
  "properties": {
    "text": {
      "type": "string",
      "description": "输入文本"
    }
  }
}
\`\`\`

## 3. 编写能力接入代码（支持 SDK 或零依赖标准库协议）
如果环境中已有 \`hub_sdk\`（Python）或可用 \`hub codegen provider --lang <python|ts|rust>\`，可直接使用 SDK 装饰器绑定业务函数。
若在独立项目中零依赖接入，HUB 采用极简的 **UTF-8 单行 JSON-RPC 2.0（以 \`\\n\` 分帧）回环 TCP 协议**：
1. 从环境变量读取 \`HUB_ENDPOINT\`（\`host:port\`）、\`HUB_TOKEN\`、\`HUB_TOOL_ID\`（\`attached\` 模式则读取 \`<HUB_HOME>/run/endpoint.json\`）。
2. 建立 TCP 连接后首帧发送 \`hub.hello\` 握手：
   \`{"jsonrpc":"2.0","id":1,"method":"hub.hello","params":{"token":HUB_TOKEN,"tool_id":HUB_TOOL_ID,"version":{"major":1,"minor":0}}}\`
3. 发送 \`hub.register\` 注册当前连接提供的能力：
   \`{"jsonrpc":"2.0","id":2,"method":"hub.register","params":{"capabilities":[{"name":"run","description":"执行任务","streaming":false}]}}\`
4. 循环读取 HUB 下发的消息：
   - 收到 \`tool.invoke\`：从 \`params.input\` 取参数执行业务逻辑，返回 \`{"jsonrpc":"2.0","id":请求id,"result":{"output":结果对象}}\`（注意返回体必须包在 \`result.output\` 中且符合 \`output\` Schema！）。
   - 执行期间可随时向 HUB 发送单向通知上报进度或日志：
     - 进度：\`{"jsonrpc":"2.0","method":"$/progress","params":{"progress":0.5,"message":"处理中"}}\`
     - 日志：\`{"jsonrpc":"2.0","method":"$/log","params":{"level":"info","message":"详细日志"}}\`
   - 收到 \`tool.shutdown\`（或 \`oneshot\` 完成单次调用后）正常退出。

零依赖 Python 最小可运行接入模板（\`main.py\`）：
\`\`\`python
import json
import os
import socket

def send(stream, payload):
    stream.write(json.dumps(payload, ensure_ascii=False) + "\\n")
    stream.flush()

def run_capability(input_data):
    # 在此调用已有业务逻辑，并返回符合 output schema 的字典
    return {"text": input_data.get("text", "")}

def main():
    host, port = os.environ["HUB_ENDPOINT"].rsplit(":", 1)
    token = os.environ["HUB_TOKEN"]
    tool_id = os.environ["HUB_TOOL_ID"]
    is_oneshot = os.environ.get("HUB_MODE", "oneshot") == "oneshot"

    with socket.create_connection((host, int(port)), timeout=30) as sock:
        sock.settimeout(None)
        stream = sock.makefile("rw", encoding="utf-8", newline="\\n")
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
                    send(stream, {"jsonrpc": "2.0", "method": "$/log", "params": {"level": "info", "message": "开始执行能力"}})
                    output = run_capability(msg["params"].get("input", {}))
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
\`\`\`

## 4. 校验、登记与实调验证（必须全部通过）
请依次执行以下命令，若报错请根据字段提示修正，直到退出码全部为 \`0\`：
\`\`\`sh
# 1. 校验 hub.tool.toml 清单与输入输出 JSON Schema
hub dev validate <工具目录>

# 2. 登记到 HUB 开发仓库区（自动托管至 <HUB_HOME>/repos/<tool.id>，默认以开发态运行）
hub dev link <工具目录>

# 3. 发起真实端到端调用并检查日志
hub dev call <tool.id>.<能力名> --input "{\\"text\\":\\"hello\\"}"
hub logs <tool.id>
\`\`\`

全部验证通过后，请告知我点击 HUB 窗口最左侧的 **刷新** 按钮即可在「应用」中使用该工具。
`;
}

/**
 * 生成可直接发送给 AI Agent 的《HUB 工具发版与无锁升级指引》。
 */
export function buildAiToolPublishDoc({
  language,
  hubHome,
  toolId,
  currentVersion,
}: AiPublishDocOptions): string {
  const resolvedHome =
    hubHome?.trim() ||
    (language === "zh"
      ? "默认 ~/.hub（Windows 为 %USERPROFILE%\\.hub）"
      : "default ~/.hub (%USERPROFILE%\\.hub on Windows)");
  const normalizedHome = hubHome?.trim()
    ? hubHome.trim().replaceAll("\\", "/")
    : "~/.hub";
  const repoDir = `${normalizedHome}/repos/${toolId}`;
  const publishSkill = `${normalizedHome}/skills/hub-tool-publish/SKILL.md`;

  if (language === "en") {
    return `# HUB Tool Release & Lock-Free Publish Task (${toolId})

Please publish a new release for tool \`${toolId}\`${currentVersion ? ` (current version: \`${currentVersion}\`)` : ""} into **HUB**:
1. Read \`${publishSkill}\` first and follow every step.
2. Inspect the managed source repository at \`${repoDir}\` (Active \`HUB_HOME\`: \`${resolvedHome}\`).
3. Bump \`[tool].version\` in \`hub.tool.toml\` (SemVer), run the project's own build/bundle steps if needed, and assemble a clean staging folder containing only runtime-required files (\`hub.tool.toml\`, \`schemas/\`, and built entrypoints — exclude \`.git\`, \`node_modules\`, \`.venv\`, \`target\`, etc.).
4. Validate & publish into CAS-backed \`releases/${toolId}/<new_version>/\` (which atomically switches \`releases/${toolId}/current\` and refreshes \`bin/${toolId}.exe\` even if an older version is still open):
\`\`\`sh
hub dev validate <staging-dir>
hub install <staging-dir>
hub tool use-release ${toolId}
\`\`\`
5. Run a smoke call via \`hub dev call ${toolId}.<capability> ...\` to confirm \`release\` mode works cleanly with \`userdata/${toolId}/release/\`, then delete the temporary staging directory.
`;
  }

  return `# HUB 工具正式发版与无锁升级任务（${toolId}）

请作为 AI Agent 帮我将工具 \`${toolId}\`${currentVersion ? `（当前版本：\`${currentVersion}\`）` : ""} 打包并发布为 **HUB 正式版本**：
1. 请先阅读本地发版规范 Skill：\`${publishSkill}\`，严格遵循其中的纯净构建与 CAS 发版流程。
2. 检查受管源码仓库：\`${repoDir}\`（当前 \`HUB_HOME\`：\`${resolvedHome}\`）。
3. 递增 \`hub.tool.toml\` 中的 \`[tool].version\`（SemVer），按项目自身技术栈执行编译/打包脚本，并将运行所需的最小纯净产物组装到临时 \`staging\` 目录（必须包含 \`hub.tool.toml\`、\`schemas/\` 与运行入口产物；严禁混入 \`.git\`、\`.venv\`、\`node_modules\`、\`target\` 或本地调试垃圾）。
4. 执行清单校验与 CAS 去重安装（自动写入 \`releases/${toolId}/<新版本>/\`，原子切换 \`releases/${toolId}/current\` 目录联接并同步 \`bin/${toolId}.exe\` 固定入口，即使旧版进程被占用也不会锁死）：
\`\`\`sh
hub dev validate <staging目录>
hub install <staging目录>
hub tool use-release ${toolId}
\`\`\`
5. 使用 \`hub dev call ${toolId}.<能力名> ...\` 实调验证正式版（确认读写 \`userdata/${toolId}/release/\` 正常），随后清理临时 \`staging\` 目录，并告知我点击 HUB 左上角 **刷新** 验收。
`;
}

/**
 * 将文本复制到系统剪贴板（优先使用 Clipboard API，回退隐藏 textarea 拷贝）。
 */
export async function copyTextToClipboard(text: string): Promise<boolean> {
  if (
    typeof navigator !== "undefined" &&
    navigator.clipboard &&
    typeof navigator.clipboard.writeText === "function"
  ) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // 回退到传统 execCommand 方案
    }
  }
  if (typeof document === "undefined") return false;
  try {
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.setAttribute("readonly", "true");
    textarea.style.position = "fixed";
    textarea.style.opacity = "0";
    textarea.style.pointerEvents = "none";
    document.body.appendChild(textarea);
    textarea.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(textarea);
    return ok;
  } catch {
    return false;
  }
}
