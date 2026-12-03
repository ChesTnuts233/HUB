# HUB TypeScript SDK

支持仓库声明的 Node.js 22.14.0。源码直接导入 `.ts`，在该版本须显式使用 `--experimental-strip-types`；也可由应用构建器编译。SDK 提供 TCP/stdio 行帧适配器和 endpoint.json 发现，也保留 `LineTransport` 接口供自定义传输接入。

```ts
const client = await connectFromEndpointFile(endpointPath, "com.example.tool");
const result = await client.invoke("com.example.other.echo", { text: "hello" });
await client.close();
```

请先从 `crates/hub-protocol/schemas/` 读取协议 Schema；集成时不得自行定义不同的消息字段。

仓库根目录执行 `pnpm --filter @hub/sdk test` 或 `pnpm test`，SDK 的 package 脚本已携带该 flag。直接执行测试可用 `node --experimental-strip-types --test sdks/typescript/test/*.test.mjs`。启动示例用 `node --experimental-strip-types examples/node-tool/main.mjs`，运行前配置 HUB_ENDPOINT/HUB_TOKEN/HUB_TOOL_ID。Node 22.14.0 下已实际通过 15 项测试、根 pnpm test，以及示例握手/注册/进度/能力调用；Node 会输出类型剥离的 ExperimentalWarning。

可复现的示例验收：`python -I -B examples/node-tool/smoke.py --node <Node22.14的可执行文件>`。脚本仅使用标准库，在项目 target 内隔离 home/temp，使用受控 TCP 对端，并仅回收本次启动的常驻工具；不替代 C12 真实 hubd 联调。
