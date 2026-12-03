export const UI_BRIDGE_CHANNEL = "hub.plugin.ui" as const;
export const UI_BRIDGE_VERSION = 1 as const;
const MAX_CALL_INPUT = 256 * 1024;
const MAX_MESSAGE = 512 * 1024;
const MAX_PENDING = 8;
const MAX_SEEN = 1024;
const MAX_CALL_FEEDBACK = 200;
const MAX_FEEDBACK_BYTES = 256 * 1024;
const MAX_REQUESTS_PER_WINDOW = 60;
const HANDSHAKE_TIMEOUT_MS = 5_000;
const UUID_V4 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

export type UiOwner = { kind: "tool" | "plugin"; id: string };
export type UiBinding = {
  contextId: string;
  frameId: string;
  nonce: string;
  sessionId: string;
  ownerVersion: string;
};
export type UiMountReceipt = {
  kind: "ui-mounted";
  binding: UiBinding;
  owner: UiOwner;
  contributionId: string;
  contributionKind?: "panel" | "menu" | "tool_action";
  placement?: "panel" | "main-menu" | "tool-context";
  toolContext?: { toolId: string; version: string } | null;
  entryUrl: string;
  allowedMethods: string[];
  allowedCapabilities: string[];
};
export type UiCall = {
  id: string;
  method: string;
  params: Record<string, unknown>;
};
export type UiAdapter = {
  mount(input: {
    owner: UiOwner;
    contributionId: string;
    frameId: string;
    contributionKind?: "panel" | "menu" | "tool_action";
    ownerVersion?: string;
    toolContext?: { toolId: string; version: string } | null;
  }): Promise<UiMountReceipt>;
  request(input: { binding: UiBinding; call: UiCall }): Promise<{
    kind: "ui-result";
    contextId: string;
    id: string;
    result: unknown;
  }>;
  unmount(input: {
    binding: UiBinding;
  }): Promise<{ kind: "ui-unmounted"; contextId: string; closed: true }>;
  subscribe(listener: (event: UiBridgeEvent) => void): Promise<() => void>;
};
export type UiMountInput = {
  owner: UiOwner;
  contributionId: string;
  frameId: string;
  contributionKind?: "panel" | "menu" | "tool_action";
  ownerVersion?: string;
  toolContext?: { toolId: string; version: string } | null;
};
export type UiBridgeEvent = {
  sessionId: string;
  seq: number;
  type: "ui.feedback" | "ui.revoked" | "ui.closed";
  data: Record<string, unknown>;
};
export type UiFrameWindow = {
  postMessage(
    message: unknown,
    targetOrigin: string,
    transfer?: Transferable[],
  ): void;
};
export type UiFrameLike = {
  contentWindow: UiFrameWindow | null;
  sandbox: DOMTokenList | { contains(value: string): boolean };
};
export type UiMessageEventLike = {
  source: unknown;
  origin: string;
  data: unknown;
};
export type UiBridgeState = "loading" | "connected" | "unavailable" | "offline";

export class UiBridgeError extends Error {
  readonly code: string;
  constructor(code: string, message: string) {
    super(message);
    this.code = code;
    this.name = "UiBridgeError";
  }
}
type Pending = {
  method: string;
  feedbackCount: number;
  feedbackBytes: number;
  invocationIds: Set<string>;
};

/** 单 frame 生产桥。调用方必须先经过 native capability gate。 */
export class UiContributionBridge {
  readonly receipt: UiMountReceipt;
  readonly generation: number;
  state: UiBridgeState = "loading";
  private readonly adapter: UiAdapter;
  private readonly frame: UiFrameLike;
  private readonly expectedOrigin: string;
  private readonly opaqueSandbox: boolean;
  private readonly onState?: (state: UiBridgeState, error?: string) => void;
  private readonly isGenerationCurrent: () => boolean;
  private readonly makeChallenge: () => string;
  private readonly makeChannel: () => MessageChannel;
  private readonly seen = new Set<string>();
  private readonly pending = new Map<string, Pending>();
  private readonly seenRequests: number[] = [];
  private readonly invocationOwners = new Map<string, string>();
  private readonly unlisten: () => void;
  private port: MessagePort | null = null;
  private challenge = "";
  private sequence = 0;
  private handshakeUsed = false;
  private portReady = false;
  private closed = false;
  private nativeCloseStatus: "open" | "pending" | "failed" | "closed" = "open";
  private disposePromise: Promise<void> | null = null;
  private handshakeTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(options: {
    adapter: UiAdapter;
    frame: UiFrameLike;
    receipt: UiMountReceipt;
    expectedOrigin: string;
    opaqueSandbox: boolean;
    generation: number;
    isGenerationCurrent?: () => boolean;
    listenWindow: (listener: (event: UiMessageEventLike) => void) => () => void;
    onState?: (state: UiBridgeState, error?: string) => void;
    makeChallenge?: () => string;
    makeChannel?: () => MessageChannel;
  }) {
    this.adapter = options.adapter;
    this.frame = options.frame;
    this.receipt = options.receipt;
    this.expectedOrigin = options.expectedOrigin;
    this.opaqueSandbox = options.opaqueSandbox;
    this.generation = options.generation;
    this.onState = options.onState;
    this.isGenerationCurrent = options.isGenerationCurrent ?? (() => true);
    this.makeChallenge = options.makeChallenge ?? randomChallenge;
    this.makeChannel = options.makeChannel ?? (() => new MessageChannel());
    if (!this.frame.contentWindow || !validMountReceipt(this.receipt))
      throw new UiBridgeError(
        "invalid_response",
        "UI mount receipt is invalid.",
      );
    if (
      !options.opaqueSandbox ||
      !this.frame.sandbox.contains("allow-scripts") ||
      this.frame.sandbox.contains("allow-same-origin")
    )
      throw new UiBridgeError(
        "permission",
        "Custom UI frames must use the scripts-only opaque sandbox.",
      );
    if (
      !isContextEntryUrl(
        this.receipt.entryUrl,
        this.receipt.binding.contextId,
      ) ||
      new URL(this.receipt.entryUrl).origin !== this.expectedOrigin
    )
      throw new UiBridgeError(
        "permission",
        "Expected origin must match the native mount entry URL.",
      );
    this.challenge = this.makeChallenge();
    if (!/^[0-9a-f]{64}$/.test(this.challenge))
      throw new UiBridgeError(
        "invalid_input",
        "Local UI bridge challenge must be 64 lowercase hexadecimal characters.",
      );
    this.unlisten = options.listenWindow((event) =>
      this.handleWindowMessage(event),
    );
    this.handshakeTimer = setTimeout(() => {
      this.failBridge("timeout", "Custom UI MessagePort handshake timed out.");
    }, HANDSHAKE_TIMEOUT_MS);
    const informationalToolId =
      this.receipt.contributionKind === "tool_action"
        ? this.receipt.toolContext?.toolId
        : undefined;
    this.frame.contentWindow.postMessage(
      {
        channel: UI_BRIDGE_CHANNEL,
        version: UI_BRIDGE_VERSION,
        type: "hub.ui.challenge",
        challenge: this.challenge,
        ...(informationalToolId === undefined
          ? {}
          : { toolId: informationalToolId }),
      },
      "*",
    );
  }

  handleWindowMessage(event: UiMessageEventLike): boolean {
    if (
      this.closed ||
      !this.isGenerationCurrent() ||
      this.handshakeUsed ||
      event.source !== this.frame.contentWindow
    )
      return false;
    if (
      event.origin !== this.expectedOrigin &&
      !(this.opaqueSandbox && event.origin === "null")
    )
      return false;
    const data = event.data;
    if (
      !exactObject(data, ["channel", "version", "type", "challenge"]) ||
      data.channel !== UI_BRIDGE_CHANNEL ||
      data.version !== UI_BRIDGE_VERSION ||
      data.type !== "hub.ui.ready" ||
      data.challenge !== this.challenge
    )
      return false;
    this.handshakeUsed = true;
    const channel = this.makeChannel();
    this.port = channel.port1;
    this.port.onmessage = (message) =>
      void this.handlePortMessage(message.data);
    this.port.onmessageerror = () =>
      this.failBridge(
        "invalid_response",
        "Custom UI sent an unreadable message.",
      );
    this.port.start();
    this.frame.contentWindow?.postMessage(
      {
        channel: UI_BRIDGE_CHANNEL,
        version: UI_BRIDGE_VERSION,
        type: "hub.ui.connect",
        challenge: this.challenge,
      },
      this.opaqueSandbox ? "*" : this.expectedOrigin,
      [channel.port2],
    );
    return true;
  }

  acceptEvent(event: UiBridgeEvent): boolean {
    if (
      !this.isGenerationCurrent() ||
      event.sessionId !== this.receipt.binding.sessionId ||
      !Number.isSafeInteger(event.seq) ||
      event.seq <= this.sequence
    )
      return false;
    if (this.nativeCloseStatus === "closed") return false;
    const data = event.data;
    if (
      data.contextId !== this.receipt.binding.contextId ||
      data.frameId !== this.receipt.binding.frameId
    )
      return false;
    this.sequence = event.seq;
    if (event.type === "ui.feedback")
      return !this.closed && this.forwardFeedback(data);
    if (event.type === "ui.revoked") {
      this.closeLocal({
        code: "offline",
        message: "Custom UI context is no longer available.",
      });
      this.nativeCloseStatus = "pending";
      this.publishState("offline", "Custom UI authorization was revoked.");
      return true;
    }
    this.closeLocal({
      code: "offline",
      message:
        data.closed === false
          ? "Native UI context closure failed and remains pending."
          : "Custom UI context closed.",
    });
    if (data.closed === false) {
      this.nativeCloseStatus = "failed";
      this.publishState(
        "unavailable",
        "Native UI context closure failed and remains pending.",
      );
    } else {
      this.nativeCloseStatus = "closed";
      this.publishState("offline");
    }
    return true;
  }

  dispose(): Promise<void> {
    if (this.disposePromise) return this.disposePromise;
    if (this.nativeCloseStatus === "closed") return Promise.resolve();
    this.closeLocal({
      code: "offline",
      message: "Custom UI context is closing.",
    });
    this.nativeCloseStatus = "pending";
    this.disposePromise = Promise.resolve()
      .then(() => this.adapter.unmount({ binding: this.receipt.binding }))
      .then((receipt) => {
        if (
          receipt.kind !== "ui-unmounted" ||
          receipt.contextId !== this.receipt.binding.contextId ||
          receipt.closed !== true
        )
          throw new UiBridgeError(
            "invalid_response",
            "Desktop service returned an invalid UI unmount receipt.",
          );
        this.nativeCloseStatus = "closed";
        this.publishState("offline");
      })
      .catch((error: unknown) => {
        this.disposePromise = null;
        if (this.nativeCloseStatus !== "closed" && this.isGenerationCurrent()) {
          this.nativeCloseStatus = "failed";
          this.publishState("unavailable", safeError(error).message);
        }
        throw error;
      });
    return this.disposePromise;
  }

  private async handlePortMessage(value: unknown): Promise<void> {
    if (this.closed || !this.port) return;
    if (!this.isGenerationCurrent()) {
      this.failBridge("offline", "Custom UI navigation generation expired.");
      return;
    }
    if (!this.portReady) {
      if (
        exactObject(value, ["channel", "version", "nonce", "type"]) &&
        value.channel === UI_BRIDGE_CHANNEL &&
        value.version === UI_BRIDGE_VERSION &&
        value.nonce === this.challenge &&
        value.type === "hub.ui.port-ready"
      ) {
        this.portReady = true;
        if (this.handshakeTimer) clearTimeout(this.handshakeTimer);
        this.handshakeTimer = null;
        this.publishState("connected");
        return;
      }
      this.failBridge(
        "invalid_response",
        "Custom UI MessagePort handshake was invalid.",
      );
      return;
    }
    if (
      !exactObject(value, [
        "channel",
        "version",
        "nonce",
        "id",
        "method",
        "params",
      ]) ||
      value.channel !== UI_BRIDGE_CHANNEL ||
      value.version !== UI_BRIDGE_VERSION ||
      value.nonce !== this.challenge ||
      typeof value.id !== "string" ||
      !UUID_V4.test(value.id) ||
      typeof value.method !== "string" ||
      !plainRecord(value.params)
    ) {
      this.failBridge(
        "invalid_input",
        "Custom UI sent a malformed bridge request.",
      );
      return;
    }
    let bytes: number;
    try {
      bytes = byteLength(value);
    } catch {
      this.failBridge(
        "invalid_input",
        "Custom UI sent a non-JSON bridge request.",
      );
      return;
    }
    const inputBytes =
      value.method === "tool.invoke" ? byteLength(value.params.input) : 0;
    if (
      !isJsonValue(value) ||
      bytes > MAX_MESSAGE ||
      inputBytes > MAX_CALL_INPUT
    ) {
      this.failBridge(
        "invalid_input",
        "Custom UI request exceeded the message size limit or contained a non-JSON value.",
      );
      return;
    }
    const now = Date.now();
    while (this.seenRequests.length && now - this.seenRequests[0]! >= 60_000)
      this.seenRequests.shift();
    if (
      this.seenRequests.length >= MAX_REQUESTS_PER_WINDOW ||
      this.seen.size >= MAX_SEEN ||
      this.seen.has(value.id)
    ) {
      this.failBridge(
        "conflict",
        "Custom UI bridge request budget was exceeded or an id was replayed.",
      );
      return;
    }
    this.seen.add(value.id);
    this.seenRequests.push(now);
    const method = value.method;
    if (
      !this.receipt.allowedMethods.includes(method) ||
      !validCall(
        method,
        value.params,
        this.receipt.allowedCapabilities,
        this.invocationOwners,
      )
    ) {
      this.reply(value.id, false, {
        code: "permission",
        message: "Custom UI method or parameters are not allowed.",
      });
      return;
    }
    const call: UiCall = { id: value.id, method, params: value.params };
    if (
      byteLength({ type: "ui.request", binding: this.receipt.binding, call }) >
      MAX_MESSAGE
    ) {
      this.failBridge(
        "invalid_input",
        "Custom UI request exceeded the public IPC size limit.",
      );
      return;
    }
    const regularCount = [...this.pending.values()].filter(
      (item) => item.method !== "call.cancel",
    ).length;
    if (
      this.pending.size >= (method === "call.cancel" ? 10 : MAX_PENDING) ||
      (method !== "call.cancel" && regularCount >= MAX_PENDING)
    ) {
      this.reply(value.id, false, {
        code: "conflict",
        message: "Custom UI has too many in-flight requests.",
      });
      return;
    }
    const pending: Pending = {
      method,
      feedbackCount: 0,
      feedbackBytes: 0,
      invocationIds: new Set(method === "tool.invoke" ? [call.id] : []),
    };
    this.pending.set(value.id, pending);
    if (method === "tool.invoke") this.invocationOwners.set(call.id, call.id);
    try {
      const receipt = await this.adapter.request({
        binding: this.receipt.binding,
        call,
      });
      if (this.closed || this.pending.get(value.id) !== pending) return;
      if (
        receipt.kind !== "ui-result" ||
        receipt.contextId !== this.receipt.binding.contextId ||
        receipt.id !== value.id
      )
        throw new UiBridgeError(
          "invalid_response",
          "Desktop service returned a result for another UI call.",
        );
      this.reply(value.id, true, receipt.result);
    } catch (error) {
      if (!this.closed && this.pending.get(value.id) === pending)
        this.reply(value.id, false, safeError(error));
    } finally {
      if (this.pending.get(value.id) === pending) this.pending.delete(value.id);
      for (const invocationId of pending.invocationIds)
        if (this.invocationOwners.get(invocationId) === value.id)
          this.invocationOwners.delete(invocationId);
    }
  }

  private forwardFeedback(event: Record<string, unknown>): boolean {
    if (
      (event.method !== "tool.progress" && event.method !== "tool.log") ||
      typeof event.id !== "string" ||
      !this.pending.has(event.id) ||
      !plainRecord(event.data)
    )
      return false;
    const pending = this.pending.get(event.id)!;
    if (
      pending.method !== "tool.invoke" ||
      event.data.invocation_id !== event.id ||
      this.invocationOwners.get(event.id) !== event.id
    )
      return false;
    let bytes: number;
    try {
      bytes = byteLength(event);
    } catch {
      return false;
    }
    if (
      ++pending.feedbackCount > MAX_CALL_FEEDBACK ||
      pending.feedbackBytes + bytes > MAX_FEEDBACK_BYTES
    ) {
      this.failBridge(
        "invalid_input",
        "Custom UI feedback budget was exceeded.",
      );
      return false;
    }
    const forwarded = {
      channel: UI_BRIDGE_CHANNEL,
      version: UI_BRIDGE_VERSION,
      nonce: this.challenge,
      type: "hub.ui.feedback",
      id: event.id,
      method: event.method,
      data: event.data,
    };
    const forwardedBytes = byteLength(forwarded);
    if (pending.feedbackBytes + forwardedBytes > MAX_FEEDBACK_BYTES) {
      this.failBridge(
        "invalid_input",
        "Custom UI feedback budget was exceeded.",
      );
      return false;
    }
    pending.feedbackBytes += forwardedBytes;
    if (
      pending.method === "tool.invoke" &&
      event.data.invocation_id === event.id &&
      this.invocationOwners.get(event.id) === event.id
    ) {
      pending.invocationIds.add(event.id);
    }
    this.port?.postMessage(forwarded);
    return true;
  }
  private reply(id: string, ok: boolean, value: unknown): void {
    if (!this.closed)
      this.port?.postMessage({
        channel: UI_BRIDGE_CHANNEL,
        version: UI_BRIDGE_VERSION,
        nonce: this.challenge,
        type: ok ? "hub.ui.result" : "hub.ui.error",
        id,
        ...(ok ? { result: value } : { error: value }),
      });
  }
  private failBridge(code: string, message: string): void {
    this.closeLocal({ code, message });
    this.publishState(code === "offline" ? "offline" : "unavailable", message);
    void this.dispose().catch(() => undefined);
  }
  private closeLocal(failure?: { code: string; message: string }): void {
    if (this.closed) return;
    if (failure && this.portReady && this.port) {
      for (const id of this.pending.keys())
        this.port.postMessage({
          channel: UI_BRIDGE_CHANNEL,
          version: UI_BRIDGE_VERSION,
          nonce: this.challenge,
          type: "hub.ui.error",
          id,
          error: failure,
        });
    }
    this.closed = true;
    if (this.handshakeTimer) clearTimeout(this.handshakeTimer);
    this.handshakeTimer = null;
    this.unlisten();
    this.port?.close();
    this.port = null;
    this.pending.clear();
    this.invocationOwners.clear();
  }
  private publishState(state: UiBridgeState, error?: string): boolean {
    if (!this.isGenerationCurrent()) return false;
    this.state = state;
    this.onState?.(state, error);
    return true;
  }
}

export function createGenerationGuardedStatePublisher(
  generation: number,
  currentGeneration: () => number,
  publish: (state: UiBridgeState, error?: string) => void,
): (state: UiBridgeState, error?: string) => boolean {
  return (state, error) => {
    if (currentGeneration() !== generation) return false;
    publish(state, error);
    return true;
  };
}

export function isUiMountAvailable(
  capabilities: readonly string[],
  source: "desktop" | "demo",
): boolean {
  return (
    source === "desktop" &&
    capabilities.includes("ui.mount") &&
    capabilities.includes("ui.request") &&
    capabilities.includes("ui.unmount")
  );
}
export function validUiMountInput(input: UiMountInput): boolean {
  const kind = input.contributionKind ?? "panel";
  if (kind !== "panel" && kind !== "menu" && kind !== "tool_action")
    return false;
  if (
    input.ownerVersion !== undefined &&
    (typeof input.ownerVersion !== "string" || input.ownerVersion.length === 0)
  )
    return false;
  if (
    input.toolContext !== undefined &&
    input.toolContext !== null &&
    kind !== "tool_action"
  )
    return false;
  if (kind === "panel")
    return input.ownerVersion === undefined || input.ownerVersion.length > 0;
  if (!input.ownerVersion || input.ownerVersion.length === 0) return false;
  if (kind === "menu") return input.toolContext == null;
  return Boolean(
    input.toolContext &&
    exactObject(input.toolContext, ["toolId", "version"]) &&
    input.toolContext.toolId.length > 0 &&
    input.toolContext.version.length > 0,
  );
}
export function isContextEntryUrl(value: string, contextId: string): boolean {
  try {
    const url = new URL(value);
    if (url.username || url.password || url.search || url.hash || url.port)
      return false;
    if (url.protocol === "http:")
      return url.hostname === "hub-ui." + contextId + ".localhost";
    if (url.protocol === "hub-ui:")
      return url.hostname === contextId + ".localhost";
    return false;
  } catch {
    return false;
  }
}
export function validMountReceipt(r: UiMountReceipt): boolean {
  const legacyPanelReceipt =
    r.contributionKind === undefined &&
    r.placement === undefined &&
    r.toolContext === undefined;
  const contributionKind = r.contributionKind ?? "panel";
  if (
    contributionKind !== "panel" &&
    contributionKind !== "menu" &&
    contributionKind !== "tool_action"
  )
    return false;
  const expectedPlacement =
    contributionKind === "panel"
      ? "panel"
      : contributionKind === "menu"
        ? "main-menu"
        : "tool-context";
  return (
    (legacyPanelReceipt
      ? exactObject(r, [
          "kind",
          "binding",
          "owner",
          "contributionId",
          "entryUrl",
          "allowedMethods",
          "allowedCapabilities",
        ])
      : exactObject(r, [
          "kind",
          "binding",
          "owner",
          "contributionId",
          "contributionKind",
          "placement",
          "toolContext",
          "entryUrl",
          "allowedMethods",
          "allowedCapabilities",
        ])) &&
    r.kind === "ui-mounted" &&
    exactObject(r.binding, [
      "contextId",
      "frameId",
      "nonce",
      "sessionId",
      "ownerVersion",
    ]) &&
    typeof r.binding.contextId === "string" &&
    r.binding.contextId.length > 0 &&
    UUID_V4.test(r.binding.frameId) &&
    /^[0-9a-f]{64}$/.test(r.binding.nonce) &&
    typeof r.binding.sessionId === "string" &&
    r.binding.sessionId.length > 0 &&
    typeof r.binding.ownerVersion === "string" &&
    exactObject(r.owner, ["kind", "id"]) &&
    (r.owner.kind === "tool" || r.owner.kind === "plugin") &&
    typeof r.owner.id === "string" &&
    r.owner.id.length > 0 &&
    typeof r.contributionId === "string" &&
    typeof r.entryUrl === "string" &&
    Array.isArray(r.allowedMethods) &&
    r.allowedMethods.every((v) => typeof v === "string") &&
    Array.isArray(r.allowedCapabilities) &&
    r.allowedCapabilities.every((v) => typeof v === "string") &&
    (legacyPanelReceipt ||
      (r.contributionKind === contributionKind &&
        r.placement === expectedPlacement &&
        (contributionKind === "tool_action"
          ? !!r.toolContext &&
            exactObject(r.toolContext, ["toolId", "version"]) &&
            typeof r.toolContext.toolId === "string" &&
            r.toolContext.toolId.length > 0 &&
            typeof r.toolContext.version === "string" &&
            r.toolContext.version.length > 0
          : r.toolContext === null)))
  );
}
function validCall(
  method: string,
  p: Record<string, unknown>,
  capabilities: string[],
  owned: Map<string, string>,
): boolean {
  if (method === "catalog.list")
    return (
      only(p, ["category"]) &&
      (p.category === undefined ||
        (typeof p.category === "string" &&
          new TextEncoder().encode(p.category).length <= 128))
    );
  if (method === "catalog.describe")
    return (
      only(p, ["capability"]) &&
      typeof p.capability === "string" &&
      capabilities.includes(p.capability)
    );
  if (method === "tool.invoke")
    return (
      only(p, ["capability", "input", "timeoutMs"]) &&
      typeof p.capability === "string" &&
      capabilities.includes(p.capability) &&
      plainRecord(p.input) &&
      (p.timeoutMs === undefined ||
        (Number.isInteger(p.timeoutMs) &&
          Number(p.timeoutMs) >= 1 &&
          Number(p.timeoutMs) <= 30_000))
    );
  if (method === "call.cancel")
    return (
      only(p, ["invocationId"]) &&
      typeof p.invocationId === "string" &&
      UUID_V4.test(p.invocationId) &&
      owned.has(p.invocationId)
    );
  return false;
}
function only(r: Record<string, unknown>, keys: string[]): boolean {
  return Object.keys(r).every((key) => keys.includes(key));
}
function plainRecord(v: unknown): v is Record<string, unknown> {
  return (
    !!v &&
    typeof v === "object" &&
    !Array.isArray(v) &&
    (Object.getPrototypeOf(v) === Object.prototype ||
      Object.getPrototypeOf(v) === null)
  );
}
function exactObject(v: unknown, keys: string[]): v is Record<string, unknown> {
  return (
    plainRecord(v) &&
    Object.keys(v).length === keys.length &&
    Object.keys(v).every((key) => keys.includes(key))
  );
}
function byteLength(v: unknown): number {
  return new TextEncoder().encode(JSON.stringify(v)).length;
}
function isJsonValue(root: unknown): boolean {
  const stack: Array<{ value: unknown; depth: number }> = [
    { value: root, depth: 0 },
  ];
  while (stack.length) {
    const { value, depth } = stack.pop()!;
    if (depth > 64) return false;
    if (
      value === null ||
      typeof value === "string" ||
      typeof value === "boolean"
    )
      continue;
    if (typeof value === "number") {
      if (!Number.isFinite(value)) return false;
      continue;
    }
    if (Array.isArray(value)) {
      for (const item of value) stack.push({ value: item, depth: depth + 1 });
      continue;
    }
    if (plainRecord(value)) {
      for (const item of Object.values(value))
        stack.push({ value: item, depth: depth + 1 });
      continue;
    }
    return false;
  }
  return true;
}
function safeError(error: unknown): {
  code: string;
  message: string;
  rpcCode?: number;
} {
  const v =
    error && typeof error === "object"
      ? (error as Record<string, unknown>)
      : {};
  const allowed = [
    "invalid_input",
    "permission",
    "conflict",
    "unavailable",
    "timeout",
    "offline",
    "invalid_response",
    "rpc_error",
  ];
  const code =
    typeof v.code === "string" && allowed.includes(v.code) ? v.code : "unknown";
  const messages: Record<string, string> = {
    invalid_input: "UI request was invalid.",
    permission: "UI request is not permitted.",
    conflict: "UI request conflicts with the current state.",
    unavailable: "UI capability is unavailable.",
    timeout: "UI request timed out.",
    offline: "UI connection is offline.",
    invalid_response: "Desktop service returned an invalid UI response.",
    rpc_error: "Tool request failed.",
    unknown: "UI request failed.",
  };
  return {
    code,
    message: messages[code]!,
    ...(code === "rpc_error" && Number.isInteger(v.rpcCode)
      ? { rpcCode: Number(v.rpcCode) }
      : {}),
  };
}
function randomChallenge(): string {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return [...bytes].map((v) => v.toString(16).padStart(2, "0")).join("");
}

export function isUiBridgeEvent(value: unknown): value is UiBridgeEvent {
  if (
    !exactObject(value, ["sessionId", "seq", "type", "data"]) ||
    typeof value.sessionId !== "string" ||
    !Number.isSafeInteger(value.seq) ||
    Number(value.seq) < 1 ||
    !plainRecord(value.data)
  )
    return false;
  if (value.type === "ui.feedback")
    return (
      exactObject(value.data, [
        "contextId",
        "frameId",
        "id",
        "method",
        "data",
      ]) &&
      typeof value.data.contextId === "string" &&
      typeof value.data.frameId === "string" &&
      typeof value.data.id === "string" &&
      (value.data.method === "tool.progress" ||
        value.data.method === "tool.log") &&
      plainRecord(value.data.data)
    );
  if (value.type === "ui.revoked")
    return (
      exactObject(value.data, ["contextId", "frameId", "reason", "code"]) &&
      typeof value.data.contextId === "string" &&
      typeof value.data.frameId === "string" &&
      value.data.reason === "context-closed" &&
      value.data.code === "offline"
    );
  return (
    value.type === "ui.closed" &&
    exactObject(value.data, ["contextId", "frameId", "closed"]) &&
    typeof value.data.contextId === "string" &&
    typeof value.data.frameId === "string" &&
    typeof value.data.closed === "boolean"
  );
}
