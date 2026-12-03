/** HUB Node.js SDK。协议类型由共享 JSON Schema 生成。 */
import type {
  HelloParams,
  HelloResult,
  InvokeParams,
  JsonValue,
  Request_for_AnyValue,
  Response_for_AnyValue,
  ErrorResponse,
  ProtocolVersion,
  RegisterParams,
} from "./protocol.generated.ts";
export type * from "./protocol.generated.ts";
export {
  TcpLineTransport,
  StdioLineTransport,
  connectFromEndpointFile,
  connectFromEnvironment,
} from "./tcp.ts";
export type RpcRequest = Request_for_AnyValue;
export type RpcResponse = Response_for_AnyValue | ErrorResponse;
// 读取视图的字段直接来自生成合同，允许请求、成功响应和错误响应共用分派器。
type IncomingMessage = Partial<
  RpcRequest & Omit<Response_for_AnyValue, "id"> & Omit<ErrorResponse, "id">
>;
export interface LineTransport {
  send(line: string): Promise<void>;
  receive(): Promise<string>;
  close(): Promise<void>;
}
export interface CapabilityContext {
  invocationId: string;
  signal: AbortSignal;
  isCancelled(): boolean;
  throwIfCancelled(): void;
  progress(value: number, message?: string): Promise<void>;
  log(level: string, message: string): Promise<void>;
}
type CapabilityHandler = (
  input: JsonValue,
  context: CapabilityContext,
) => JsonValue | Promise<JsonValue>;
export interface RequestOptions {
  timeoutMs?: number;
  signal?: AbortSignal;
  onProgress?: (value: number, message?: string) => void;
  onLog?: (params: JsonValue) => void;
}
export interface ReconnectTarget {
  transport: LineTransport;
  token: string;
  toolId: string;
}
type Pending = {
  resolve(value: JsonValue): void;
  reject(error: Error): void;
  cleanup(): void;
  options: RequestOptions;
};

export class HubRpcError extends Error {
  readonly code: number;
  readonly data?: JsonValue;
  constructor(code: number, message: string, data?: JsonValue) {
    super(message);
    this.code = code;
    this.data = data;
    this.name = "HubRpcError";
  }
}
const disconnected = () =>
  new HubRpcError(-32008, "HUB connection is unavailable");

/** 一个读循环分派所有响应；业务处理器独立运行，不阻塞取消和嵌套调用。 */
export class HubClient {
  #nextId = 1;
  #pending = new Map<number, Pending>();
  #closed = false;
  #connected = true;
  #handlers = new Map<
    string,
    { description: string; streaming: boolean; handler: CapabilityHandler }
  >();
  #active = new Map<string, AbortController>();
  #events = new Map<string, Array<(data: JsonValue) => void>>();
  #connector?: () => Promise<ReconnectTarget>;
  #connecting?: LineTransport;
  #registered: JsonValue[] = [];
  #transport: LineTransport;
  #sessionId: string;
  readonly toolId: string;
  readonly version: ProtocolVersion;
  private constructor(
    transport: LineTransport,
    toolId: string,
    hello: HelloResult,
  ) {
    this.#transport = transport;
    this.toolId = toolId;
    this.#sessionId = hello.session_id;
    this.version = hello.version;
  }
  get transport(): LineTransport {
    return this.#transport;
  }
  get sessionId(): string {
    return this.#sessionId;
  }
  get isConnected(): boolean {
    return this.#connected && !this.#closed;
  }

  static async handshake(
    transport: LineTransport,
    token: string,
    toolId: string,
    version: ProtocolVersion = { major: 1, minor: 0 },
    timeoutMs = 10_000,
  ): Promise<HubClient> {
    try {
      const hello = await HubClient.#hello(
        transport,
        token,
        toolId,
        version,
        timeoutMs,
      );
      const client = new HubClient(transport, toolId, hello);
      void client.#readLoop();
      return client;
    } catch (error) {
      await transport.close();
      throw error;
    }
  }
  /** 连接工厂每次重读 endpoint/token；不重放正在进行的业务请求。 */
  setReconnect(connector: () => Promise<ReconnectTarget>): void {
    this.#connector = connector;
  }
  async waitConnected(timeoutMs = 10_000): Promise<void> {
    const end = Date.now() + timeoutMs;
    while (!this.isConnected) {
      if (this.#closed) throw disconnected();
      if (Date.now() >= end)
        throw new HubRpcError(-32004, "Reconnect timed out");
      await new Promise((resolve) => setTimeout(resolve, 10));
    }
  }
  async #readLoop(): Promise<void> {
    while (!this.#closed) {
      try {
        const message = JSON.parse(
          await this.#transport.receive(),
        ) as IncomingMessage;
        if (this.#closed) return;
        if (message.jsonrpc !== "2.0")
          throw new Error("Invalid JSON-RPC message");
        if (message.method) {
          const transport = this.#transport;
          // 不 await 业务处理器，否则 tool.cancel 和嵌套 RPC 都无法接收。
          void this.#handle(
            message.method,
            message.params ?? {},
            message.id,
            transport,
          ).catch(() => {});
          continue;
        }
        if (typeof message.id !== "number") continue;
        const pending = this.#pending.get(message.id);
        if (!pending) continue;
        pending.cleanup();
        if (message.error)
          pending.reject(
            new HubRpcError(
              message.error.code,
              message.error.message,
              message.error.data,
            ),
          );
        else pending.resolve(message.result ?? null);
      } catch {
        this.#connected = false;
        this.#failPending();
        await this.#transport.close();
        if (!this.#connector || this.#closed) return;
        while (!this.#closed) {
          await new Promise((resolve) => setTimeout(resolve, 100));
          if (this.#closed) return;
          let target: ReconnectTarget | undefined;
          try {
            const deferred: Array<IncomingMessage> = [];
            target = await this.#connector();
            if (this.#closed) {
              await target.transport.close();
              return;
            }
            this.#connecting = target.transport;
            if (target.toolId !== this.toolId)
              throw new Error("Tool identity changed during reconnect");
            const hello = await HubClient.#hello(
              target.transport,
              target.token,
              target.toolId,
              this.version,
              10_000,
            );
            if (this.#closed) {
              await target.transport.close();
              return;
            }
            await HubClient.#direct(
              target.transport,
              this.#nextId++,
              "hub.register",
              { provides: this.#registered },
              10_000,
              deferred,
            );
            for (const topic of this.#events.keys())
              await HubClient.#direct(
                target.transport,
                this.#nextId++,
                "hub.event.subscribe",
                { topic },
                10_000,
                deferred,
              );
            if (this.#closed) {
              await target.transport.close();
              return;
            }
            this.#transport = target.transport;
            this.#connecting = undefined;
            this.#sessionId = hello.session_id;
            this.#connected = true;
            for (const message of deferred) {
              if (message.method)
                void this.#handle(
                  message.method,
                  message.params ?? {},
                  message.id,
                  target.transport,
                ).catch(() => {});
            }
            break;
          } catch {
            this.#connecting = undefined;
            if (target) await target.transport.close();
          }
        }
      }
    }
  }
  capability(
    name: string,
    handler: CapabilityHandler,
    metadata: { description?: string; streaming?: boolean } = {},
  ): void {
    this.#handlers.set(name, {
      description: metadata.description ?? "",
      streaming: metadata.streaming ?? false,
      handler,
    });
  }
  registerCapabilities(): Promise<JsonValue> {
    return this.register(
      [...this.#handlers].map(([name, item]) => ({
        name,
        description: item.description,
        streaming: item.streaming,
      })),
    );
  }
  async #handle(
    method: string,
    raw: JsonValue,
    id: string | number | null | undefined,
    transport: LineTransport,
  ): Promise<void> {
    const params = raw as Record<string, JsonValue>;
    if (method === "tool.cancel")
      this.#active.get(String(params.invocation_id))?.abort();
    else if (method === "tool.shutdown") await this.close();
    else if (method === "tool.invoke" && id !== undefined && id !== null) {
      const name = String(params.capability);
      const local = name.startsWith(`${this.toolId}.`)
        ? name.slice(this.toolId.length + 1)
        : name;
      const handler = this.#handlers.get(name) ?? this.#handlers.get(local);
      const invocationId = String(params.invocation_id ?? id);
      const controller = new AbortController();
      this.#active.set(invocationId, controller);
      const context: CapabilityContext = {
        invocationId,
        signal: controller.signal,
        isCancelled: () => controller.signal.aborted,
        throwIfCancelled: () => {
          if (controller.signal.aborted)
            throw new HubRpcError(-32005, "Invocation cancelled");
        },
        progress: (progress, message) =>
          this.#notify(transport, "$/progress", {
            invocation_id: invocationId,
            progress,
            ...(message === undefined ? {} : { message }),
          }),
        log: (level, message) =>
          this.#notify(transport, "$/log", {
            invocation_id: invocationId,
            level,
            message,
          }),
      };
      try {
        if (!handler) throw new HubRpcError(-32002, "Capability not found");
        const output = await handler.handler(params.input ?? null, context);
        context.throwIfCancelled();
        await transport.send(
          JSON.stringify({ jsonrpc: "2.0", id, result: { output } }),
        );
      } catch (error) {
        const rpc =
          error instanceof HubRpcError
            ? error
            : new HubRpcError(
                -32603,
                error instanceof Error ? error.message : String(error),
              );
        await transport.send(
          JSON.stringify({
            jsonrpc: "2.0",
            id,
            error: {
              code: rpc.code,
              message: rpc.message,
              ...(rpc.data === undefined ? {} : { data: rpc.data }),
            },
          }),
        );
      } finally {
        if (this.#active.get(invocationId) === controller)
          this.#active.delete(invocationId);
      }
    } else if (method === "$/progress" || method === "$/log") {
      const item = this.#pending.get(Number(params.invocation_id));
      if (method === "$/progress")
        item?.options.onProgress?.(
          Number(params.progress),
          params.message === undefined ? undefined : String(params.message),
        );
      else item?.options.onLog?.(raw);
    } else if (method === "$/event") {
      for (const [topic, callbacks] of this.#events) {
        if (
          topic === "*" ||
          topic === params.topic ||
          (topic.endsWith(".*") &&
            String(params.topic).startsWith(topic.slice(0, -1)))
        ) {
          for (const callback of callbacks) {
            try {
              callback(params.data ?? null);
            } catch {
              /* 回调错误不关闭连接。 */
            }
          }
        }
      }
    } else if (id !== undefined && id !== null)
      await transport.send(
        JSON.stringify({
          jsonrpc: "2.0",
          id,
          error: { code: -32601, message: "Method not found" },
        }),
      );
  }
  #notify(
    transport: LineTransport,
    method: string,
    params: JsonValue,
  ): Promise<void> {
    return transport.send(JSON.stringify({ jsonrpc: "2.0", method, params }));
  }
  request(
    method: string,
    params: JsonValue = {},
    onProgressOrOptions?:
      RequestOptions | ((value: number, message?: string) => void),
  ): Promise<JsonValue> {
    if (!this.isConnected) return Promise.reject(disconnected());
    const options =
      typeof onProgressOrOptions === "function"
        ? { onProgress: onProgressOrOptions }
        : (onProgressOrOptions ?? {});
    const id = this.#nextId++;
    const transport = this.#transport;
    return new Promise<JsonValue>((resolve, reject) => {
      const cleanup = () => {
        this.#pending.delete(id);
        if (timer) clearTimeout(timer);
        options.signal?.removeEventListener("abort", abort);
      };
      const stop = (code: number, message: string) => {
        if (!this.#pending.has(id)) return;
        cleanup();
        reject(new HubRpcError(code, message));
        if (method === "hub.invoke")
          void this.#notify(transport, "hub.cancel", {
            invocation_id: String(id),
          }).catch(() => {});
      };
      const abort = () => stop(-32005, "Invocation cancelled");
      this.#pending.set(id, { resolve, reject, cleanup, options });
      const timer = setTimeout(
        () => stop(-32004, "Invocation timed out"),
        options.timeoutMs ?? 30_000,
      );
      if (options.signal?.aborted) {
        abort();
        return;
      }
      options.signal?.addEventListener("abort", abort, { once: true });
      void transport
        .send(
          JSON.stringify({
            jsonrpc: "2.0",
            method,
            params,
            id,
          } satisfies RpcRequest),
        )
        .catch((error: unknown) => {
          cleanup();
          reject(error);
        });
    });
  }
  invoke(
    capability: string,
    input: JsonValue,
    timeoutMs?: number,
    onProgress?: (value: number, message?: string) => void,
    signal?: AbortSignal,
  ): Promise<JsonValue> {
    const params = {
      capability,
      input,
      ...(timeoutMs === undefined ? {} : { timeout_ms: timeoutMs }),
    } satisfies InvokeParams;
    return this.request("hub.invoke", params, {
      timeoutMs,
      onProgress,
      signal,
    });
  }
  async register(provides: JsonValue[]): Promise<JsonValue> {
    const params = { provides } as unknown as RegisterParams;
    const result = await this.request(
      "hub.register",
      params as unknown as JsonValue,
    );
    this.#registered = JSON.parse(JSON.stringify(provides)) as JsonValue[];
    return result;
  }
  publish(topic: string, data: JsonValue): Promise<JsonValue> {
    return this.request("hub.event.publish", { topic, data });
  }
  async subscribe(
    topic: string,
    callback?: (data: JsonValue) => void,
  ): Promise<JsonValue> {
    const callbacks = this.#events.get(topic) ?? [];
    const subscriber = (data: JsonValue) => callback?.(data);
    this.#events.set(topic, [...callbacks, subscriber]);
    try {
      return await this.request("hub.event.subscribe", { topic });
    } catch (error) {
      const remaining = (this.#events.get(topic) ?? []).filter(
        (item) => item !== subscriber,
      );
      if (remaining.length) this.#events.set(topic, remaining);
      else this.#events.delete(topic);
      throw error;
    }
  }
  dataGet(key: string): Promise<JsonValue> {
    return this.request("hub.data.get", { key });
  }
  dataSet(key: string, value: JsonValue): Promise<JsonValue> {
    return this.request("hub.data.set", { key, value });
  }
  dataQuery(query: JsonValue): Promise<JsonValue> {
    return this.request("hub.data.query", { query });
  }
  #failPending(): void {
    for (const item of this.#pending.values()) {
      item.cleanup();
      item.reject(disconnected());
    }
    for (const item of this.#active.values()) item.abort();
    this.#active.clear();
  }
  async close(): Promise<void> {
    this.#closed = true;
    this.#connected = false;
    this.#failPending();
    await this.#connecting?.close();
    await this.#transport.close();
  }
  static async #hello(
    transport: LineTransport,
    token: string,
    toolId: string,
    version: ProtocolVersion,
    timeoutMs: number,
  ): Promise<HelloResult> {
    const params = { token, tool_id: toolId, version } satisfies HelloParams;
    const result = (await HubClient.#direct(
      transport,
      0,
      "hub.hello",
      params as unknown as JsonValue,
      timeoutMs,
    )) as unknown as HelloResult;
    if (!result?.session_id || result.version?.major !== version.major)
      throw new HubRpcError(-32009, "Invalid or incompatible handshake");
    return result;
  }
  static async #direct(
    transport: LineTransport,
    id: number,
    method: string,
    params: JsonValue,
    timeoutMs = 10_000,
    deferred: Array<IncomingMessage> = [],
  ): Promise<JsonValue> {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const exchange = async () => {
      await transport.send(
        JSON.stringify({ jsonrpc: "2.0", method, params, id }),
      );
      for (;;) {
        const response = JSON.parse(
          await transport.receive(),
        ) as IncomingMessage;
        if (response.method) {
          if (deferred.length >= 1024)
            throw new Error("Too many messages during registration");
          deferred.push(response);
          continue;
        }
        if (response.jsonrpc !== "2.0" || response.id !== id)
          throw new Error("Unexpected JSON-RPC response");
        if (response.error)
          throw new HubRpcError(
            response.error.code,
            response.error.message,
            response.error.data,
          );
        return response.result ?? null;
      }
    };
    try {
      return await Promise.race([
        exchange(),
        new Promise<never>((_, reject) => {
          timer = setTimeout(
            () => reject(new HubRpcError(-32004, "Handshake timed out")),
            timeoutMs,
          );
        }),
      ]);
    } finally {
      if (timer) clearTimeout(timer);
    }
  }
}
