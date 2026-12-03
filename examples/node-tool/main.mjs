import { connectFromEnvironment } from "../../sdks/typescript/src/tcp.ts";
import process from "node:process";

const client = await connectFromEnvironment();
client.capability(
  "echo",
  async (input, context) => {
    await context.progress(0.5, "Node 能力正在处理");
    return input;
  },
  { description: "Node 示例能力", streaming: true },
);
await client.registerCapabilities();
await new Promise((resolve) => process.once("SIGTERM", resolve));
await client.close();
