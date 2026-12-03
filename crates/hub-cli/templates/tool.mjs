import net from "node:net";
import process from "node:process";
import console from "node:console";
import readline from "node:readline";
const toolId = "__TOOL_ID__";
const oneshot = "__ONESHOT__" === "true";
const [host, port] = process.env.HUB_ENDPOINT.split(":");
const socket = net.createConnection({ host, port: Number(port) });
const lines = readline.createInterface({ input: socket, crlfDelay: Infinity });
let nextId = 1;
const pending = new Map();
async function request(method, params) {
  const id = nextId++;
  const result = new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
  socket.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
  return result;
}
async function serve() {
  for await (const line of lines) {
    const message = JSON.parse(line);
    if (message.id !== undefined && pending.has(message.id)) {
      const item = pending.get(message.id);
      pending.delete(message.id);
      if (message.error) item.reject(new Error(message.error.message));
      else item.resolve(message.result);
      continue;
    }
    if (message.method === "tool.invoke") {
      socket.write(JSON.stringify({ jsonrpc: "2.0", id: message.id, result: { output: { pong: true, input: message.params.input } } }) + "\n");
      if (oneshot) { socket.end(); return; }
    }
  }
}
async function main() {
  await new Promise((resolve, reject) => { socket.once("connect", resolve); socket.once("error", reject); });
  const serving = serve();
  await request("hub.hello", { token: process.env.HUB_TOKEN, tool_id: toolId, version: { major: 1, minor: 0 } });
  await request("hub.register", { provides: [{ name: "ping", description: "Example capability", streaming: false }] });
  await serving;
}
main().catch((error) => { console.error(error); process.exitCode = 1; });
