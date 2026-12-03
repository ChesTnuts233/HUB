import assert from "node:assert/strict";
import test from "node:test";
import { createServer } from "node:net";
import { once } from "node:events";
import { TcpLineTransport } from "../src/tcp.ts";

test("TCP adapter frames split writes and multiple responses by newline", async () => {
  const server = createServer((socket) => {
    socket.write('{"first":');
    socket.write('1}\n{"second":2}\n');
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  assert.ok(address && typeof address !== "string");
  const transport = await TcpLineTransport.connect("127.0.0.1", address.port);
  assert.equal(await transport.receive(), '{"first":1}');
  assert.equal(await transport.receive(), '{"second":2}');
  await transport.close();
  server.close();
});

test("TCP adapter enforces its configured frame size", async () => {
  const server = createServer((socket) => socket.write("12345\n"));
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  assert.ok(address && typeof address !== "string");
  const transport = await TcpLineTransport.connect(
    "127.0.0.1",
    address.port,
    4,
  );
  await assert.rejects(transport.receive(), /configured maximum/);
  await transport.close();
  await new Promise((resolve) => server.close(resolve));
});
