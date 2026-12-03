import { useEffect, useRef, useState } from "react";
import {
  createGenerationGuardedStatePublisher,
  UiContributionBridge,
  isUiMountAvailable,
  validUiMountInput,
  isContextEntryUrl,
  validMountReceipt,
  type UiAdapter,
  type UiBinding,
  type UiBridgeEvent,
  type UiBridgeState,
  type UiMountReceipt,
  type UiOwner,
} from "./data/ui-contribution-bridge.js";

type Props = {
  source: "desktop" | "demo";
  capabilities: readonly string[];
  adapter: UiAdapter;
  owner: UiOwner;
  contributionId: string;
  sessionId: string;
  ownerVersionKey: string;
  ownerVersion?: string;
  contributionKind?: "panel" | "menu" | "tool_action";
  toolContext?: { toolId: string; version: string } | null;
  eligibleToolIds?: readonly string[];
  title: string;
  language: "zh" | "en";
  onUnmountFailure: (message: string, retry: () => Promise<void>) => void;
};

/** Native capabilities are currently not advertised, so App must not render this host yet. */
export function UiContributionHost(props: Props) {
  const frameRef = useRef<HTMLIFrameElement>(null);
  const bridgeRef = useRef<UiContributionBridge | null>(null);
  const failedBridgeRef = useRef<UiContributionBridge | null>(null);
  const navigationGeneration = useRef(0);
  const queuedEventsRef = useRef<UiBridgeEvent[]>([]);
  const [receipt, setReceipt] = useState<UiMountReceipt | null>(null);
  const [state, setState] = useState<UiBridgeState>("loading");
  const [error, setError] = useState<string | null>(null);
  const enabled = isUiMountAvailable(props.capabilities, props.source);

  useEffect(() => {
    let alive = true;
    let mounted: UiMountReceipt | null = null;
    let unlisten: (() => void) | null = null;
    queuedEventsRef.current = [];
    setReceipt(null);
    if (!enabled) {
      setState("unavailable");
      return () => {
        alive = false;
      };
    }
    setState("loading");
    setError(null);
    const frameId = crypto.randomUUID().toLowerCase();
    void (async () => {
      unlisten = await props.adapter.subscribe((event) => {
        if (
          !mounted ||
          event.sessionId !== mounted.binding.sessionId ||
          event.data.contextId !== mounted.binding.contextId ||
          event.data.frameId !== mounted.binding.frameId
        )
          return;
        const bridge = bridgeRef.current;
        if (bridge) bridge.acceptEvent(event);
        else if (
          event.type !== "ui.feedback" &&
          queuedEventsRef.current.length < 2
        )
          queuedEventsRef.current.push(event);
        else {
          setState("offline");
          setError(
            props.language === "zh"
              ? "工具界面事件缓冲已满，连接已关闭。"
              : "The tool UI event buffer is full; the connection was closed.",
          );
          const expired = mounted;
          mounted = null;
          queuedEventsRef.current = [];
          setReceipt(null);
          if (expired) {
            const retry = () => unmountUi(props.adapter, expired.binding);
            void retry().catch((reason: unknown) =>
              props.onUnmountFailure(
                safeUiError(reason, props.language),
                retry,
              ),
            );
          }
        }
      });
      if (!alive) {
        unlisten();
        return;
      }
      const mountInput = {
        owner: props.owner,
        contributionId: props.contributionId,
        frameId,
        ...(props.contributionKind === undefined
          ? {}
          : { contributionKind: props.contributionKind }),
        ...(props.ownerVersion === undefined
          ? {}
          : { ownerVersion: props.ownerVersion }),
        ...(props.toolContext === undefined
          ? {}
          : { toolContext: props.toolContext }),
      };
      if (
        !validUiMountInput(mountInput) ||
        (props.contributionKind === "tool_action" &&
          (!props.toolContext ||
            !props.eligibleToolIds?.includes(props.toolContext.toolId)))
      )
        throw new Error("The UI contribution mount context is invalid.");
      const result = await props.adapter.mount(mountInput);
      if (!validMountReceipt(result))
        throw new Error("Native UI mount receipt is invalid.");
      if (!alive) {
        const retry = () => unmountUi(props.adapter, result.binding);
        void retry().catch((reason: unknown) =>
          props.onUnmountFailure(safeUiError(reason, props.language), retry),
        );
        return;
      }
      if (
        result.owner.kind !== props.owner.kind ||
        result.owner.id !== props.owner.id ||
        result.contributionId !== props.contributionId ||
        result.binding.frameId !== frameId ||
        result.binding.sessionId !== props.sessionId ||
        (props.ownerVersion !== undefined &&
          result.binding.ownerVersion !== props.ownerVersion) ||
        (props.contributionKind !== undefined &&
          (result.contributionKind ?? "panel") !== props.contributionKind) ||
        (props.contributionKind === "tool_action" &&
          (!props.toolContext ||
            result.toolContext?.toolId !== props.toolContext.toolId ||
            result.toolContext?.version !== props.toolContext.version))
      ) {
        const retry = () => unmountUi(props.adapter, result.binding);
        void retry().catch((reason: unknown) =>
          props.onUnmountFailure(safeUiError(reason, props.language), retry),
        );
        throw new Error(
          "Native UI mount identity did not match the requested contribution.",
        );
      }
      if (!isContextEntryUrl(result.entryUrl, result.binding.contextId)) {
        const retry = () => unmountUi(props.adapter, result.binding);
        void retry().catch((reason: unknown) =>
          props.onUnmountFailure(safeUiError(reason, props.language), retry),
        );
        throw new Error(
          "Native UI entry URL is not a valid isolated resource URL.",
        );
      }
      mounted = result;
      setReceipt(result);
    })().catch((reason: unknown) => {
      if (alive) {
        setState("unavailable");
        setError(safeUiError(reason, props.language));
      }
    });
    return () => {
      alive = false;
      unlisten?.();
      const bridge = bridgeRef.current;
      bridgeRef.current = null;
      if (bridge) {
        const retry = () => bridge.dispose();
        void retry().catch((reason: unknown) =>
          props.onUnmountFailure(safeUiError(reason, props.language), retry),
        );
      } else if (failedBridgeRef.current) {
        const failed = failedBridgeRef.current;
        const retry = () => failed.dispose();
        void retry().then(
          () => {
            if (failedBridgeRef.current === failed)
              failedBridgeRef.current = null;
          },
          (reason: unknown) =>
            props.onUnmountFailure(safeUiError(reason, props.language), retry),
        );
      } else if (mounted) {
        const retry = () => unmountUi(props.adapter, mounted!.binding);
        void retry().catch((reason: unknown) =>
          props.onUnmountFailure(safeUiError(reason, props.language), retry),
        );
      }
    };
  }, [
    enabled,
    props.adapter,
    props.owner.kind,
    props.owner.id,
    props.contributionId,
    props.sessionId,
    props.ownerVersionKey,
    props.ownerVersion,
    props.contributionKind,
    props.toolContext?.toolId,
    props.toolContext?.version,
    props.eligibleToolIds,
    props.onUnmountFailure,
  ]);

  function onFrameLoad() {
    const generation = ++navigationGeneration.current;
    const frame = frameRef.current;
    if (!frame || !receipt) return;
    if (bridgeRef.current) {
      const old = bridgeRef.current;
      bridgeRef.current = null;
      void old.dispose().catch((reason: unknown) => {
        failedBridgeRef.current = old;
        setState("unavailable");
        setError(safeUiError(reason, props.language));
        props.onUnmountFailure(safeUiError(reason, props.language), () =>
          old.dispose(),
        );
      });
      setReceipt(null);
      setState("offline");
      setError(
        props.language === "zh"
          ? "工具界面发生了导航，旧连接已撤销。请关闭后重新打开。"
          : "The tool UI navigated. Its old connection was revoked; close and reopen it.",
      );
      return;
    }
    try {
      const url = new URL(receipt.entryUrl);
      const publishCurrentState = createGenerationGuardedStatePublisher(
        generation,
        () => navigationGeneration.current,
        (next, message) => {
          setState(next);
          if (message) setError(message);
        },
      );
      bridgeRef.current = new UiContributionBridge({
        adapter: props.adapter,
        frame,
        receipt,
        expectedOrigin: url.origin,
        opaqueSandbox: true,
        generation,
        isGenerationCurrent: () => navigationGeneration.current === generation,
        listenWindow: (handler) => {
          const listener = (event: MessageEvent) => handler(event);
          window.addEventListener("message", listener);
          return () => window.removeEventListener("message", listener);
        },
        onState: publishCurrentState,
      });
      for (const event of queuedEventsRef.current.splice(0))
        bridgeRef.current.acceptEvent(event);
    } catch (reason) {
      setState("unavailable");
      setError(safeUiError(reason, props.language));
      const retry = () => unmountUi(props.adapter, receipt.binding);
      void retry().catch((unmountReason: unknown) =>
        props.onUnmountFailure(
          safeUiError(unmountReason, props.language),
          retry,
        ),
      );
    }
  }

  const text =
    props.language === "zh"
      ? {
          blocked: "此桌面版本尚未启用安全的工具界面桥接。",
          loading: "正在连接工具界面…",
          online: "工具界面已连接",
          offline: "工具界面连接已关闭",
          unavailable: "工具界面不可用",
          retryClose: "重试关闭工具界面",
        }
      : {
          blocked:
            "Secure tool UI bridging is not enabled in this desktop build.",
          loading: "Connecting to tool UI…",
          online: "Tool UI connected",
          offline: "Tool UI connection closed",
          unavailable: "Tool UI unavailable",
          retryClose: "Retry closing tool UI",
        };

  return (
    <section className="ui-contribution-host" aria-label={props.title}>
      <header className="ui-contribution-host__header">
        <h2>{props.title}</h2>
        <span role="status">
          {!enabled
            ? text.blocked
            : state === "connected"
              ? text.online
              : state === "loading"
                ? text.loading
                : state === "offline"
                  ? text.offline
                  : text.unavailable}
        </span>
      </header>
      {error && <p role="alert">{error}</p>}
      {(failedBridgeRef.current ||
        (state === "unavailable" && bridgeRef.current)) && (
        <button
          type="button"
          onClick={() => {
            const target = failedBridgeRef.current ?? bridgeRef.current;
            if (!target) return;
            void target
              .dispose()
              .then(() => {
                failedBridgeRef.current = null;
                bridgeRef.current = null;
                setReceipt(null);
                setState("offline");
                setError(null);
              })
              .catch((reason: unknown) => {
                const message = safeUiError(reason, props.language);
                setError(message);
                props.onUnmountFailure(message, () => target.dispose());
              });
          }}
        >
          {text.retryClose}
        </button>
      )}
      {enabled && receipt && (
        <iframe
          ref={frameRef}
          title={props.title}
          src={receipt.entryUrl}
          sandbox="allow-scripts"
          referrerPolicy="no-referrer"
          onLoad={onFrameLoad}
        />
      )}
    </section>
  );
}

async function unmountUi(
  adapter: UiAdapter,
  binding: UiBinding,
): Promise<void> {
  const receipt = await adapter.unmount({ binding });
  if (
    receipt.kind !== "ui-unmounted" ||
    receipt.contextId !== binding.contextId ||
    receipt.closed !== true
  ) {
    throw new Error("Native UI context is still open.");
  }
}

function safeUiError(error: unknown, language: "zh" | "en"): string {
  const code =
    error &&
    typeof error === "object" &&
    "code" in error &&
    typeof error.code === "string"
      ? error.code
      : "unknown";
  const text =
    language === "zh"
      ? {
          permission: "桌面服务拒绝了此工具界面请求。",
          unavailable: "此工具界面能力当前不可用。",
          timeout: "工具界面请求超时。",
          offline: "工具界面连接已断开。",
          conflict: "工具界面请求与当前状态冲突。",
          invalid_input: "工具界面请求格式无效。",
          invalid_response: "桌面服务返回了无效的工具界面响应。",
          unknown: "工具界面操作失败。",
        }
      : {
          permission: "Desktop service denied this tool UI request.",
          unavailable: "This tool UI capability is unavailable.",
          timeout: "The tool UI request timed out.",
          offline: "The tool UI connection is offline.",
          conflict: "The tool UI request conflicts with the current state.",
          invalid_input: "The tool UI request was invalid.",
          invalid_response:
            "Desktop service returned an invalid tool UI response.",
          unknown: "The tool UI action failed.",
        };
  return text[code as keyof typeof text] ?? text.unknown;
}
