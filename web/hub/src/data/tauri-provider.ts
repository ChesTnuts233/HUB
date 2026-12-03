import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  desktopCommands,
  isHubExecuteReceipt,
  isHubUiEvent,
  isDirectoryItems,
  isCatalogResponse,
  isCatalogRefreshed,
  isHubUpdateChecked,
  isPluginSettingsResponse,
  isPluginSettingsUpdated,
  mapDesktopSnapshot,
  operationArgs,
  type DesktopCommandTransport,
  type DesktopSnapshotWire,
} from "./desktop-contract.js";
import {
  HubDataError,
  type HubDataProvider,
  type HubCatalog,
  type HubDirectoryEntry,
  type HubDirectoryPreferencePatch,
  type HubOperation,
  type HubOperationResult,
  type HubPluginSettings,
  type HubSnapshot,
} from "./model.js";
import {
  isUiBridgeEvent,
  validUiMountInput,
  validMountReceipt,
  type UiAdapter,
  type UiCall,
  type UiMountReceipt,
} from "./ui-contribution-bridge.js";

const tauriTransport: DesktopCommandTransport = {
  invoke: (command, args) => invoke(command, args),
  listen: async (event, handler) => {
    const unlisten = await listen<unknown>(event, (message) =>
      handler(message.payload as never),
    );
    return unlisten;
  },
};

export class TauriHubProvider implements HubDataProvider {
  readonly source = "desktop" as const;
  private readonly transport: DesktopCommandTransport;

  constructor(transport: DesktopCommandTransport = tauriTransport) {
    this.transport = transport;
  }

  async getDirectory(): Promise<HubDirectoryEntry[]> {
    try {
      const result = await this.transport.invoke<unknown>(
        desktopCommands.execute,
        { request: { type: "directory.get" } },
      );
      if (
        !isPlainObject(result) ||
        result.kind !== "directory" ||
        !isDirectoryItems(result.items)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid directory response.",
          "invalid_response",
          "directory.get",
        );
      return result.items;
    } catch (error) {
      throw error instanceof HubDataError ? error : mapTauriError(error);
    }
  }

  async getCatalog(): Promise<HubCatalog> {
    try {
      const result = await this.transport.invoke<unknown>(
        desktopCommands.execute,
        { request: { type: "catalog.get" } },
      );
      if (!isCatalogResponse(result))
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid catalog response.",
          "invalid_response",
          "catalog.get",
        );
      return result;
    } catch (error) {
      throw error instanceof HubDataError ? error : mapTauriError(error);
    }
  }

  async setDirectoryPreferences(input: {
    toolId: string;
    preference: HubDirectoryPreferencePatch;
  }): Promise<HubDirectoryEntry[]> {
    try {
      const result = await this.transport.invoke<unknown>(
        desktopCommands.execute,
        {
          request: {
            type: "directory.set-preferences",
            toolId: input.toolId,
            ...input.preference,
          },
        },
      );
      if (
        !isPlainObject(result) ||
        result.kind !== "directory-updated" ||
        result.toolId !== input.toolId ||
        !isDirectoryItems(result.items)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid directory update receipt.",
          "invalid_response",
          "directory.set-preferences",
        );
      return result.items;
    } catch (error) {
      throw error instanceof HubDataError ? error : mapTauriError(error);
    }
  }

  async getPluginSettings(input: {
    pluginId: string;
    contributionId: string;
  }): Promise<HubPluginSettings> {
    try {
      const result = await this.transport.invoke<unknown>(
        desktopCommands.execute,
        {
          request: {
            type: "plugin.settings.get",
            pluginId: input.pluginId,
            contributionId: input.contributionId,
          },
        },
      );
      if (
        !isPluginSettingsResponse(result, input.pluginId, input.contributionId)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid plugin settings response.",
          "invalid_response",
          "plugin.settings.get",
        );
      return result;
    } catch (error) {
      throw error instanceof HubDataError ? error : mapTauriError(error);
    }
  }

  /** UI contribution API remains unreachable until the snapshot advertises all three capabilities. */
  createUiAdapter(): UiAdapter {
    const invokeUi = <T>(request: Record<string, unknown>) =>
      this.transport.invoke<T>(desktopCommands.execute, { request });
    return {
      mount: async (input) => {
        if (!validUiMountInput(input))
          throw new HubDataError(
            "invalid-input",
            "UI mount requires the trusted kind, owner version, and current tool context.",
            "invalid_input",
            "ui.mount",
          );
        const result = await invokeUi<unknown>({ type: "ui.mount", ...input });
        const requestedKind = input.contributionKind ?? "panel";
        const receiptKind = isUiMountReceipt(result)
          ? (result.contributionKind ?? "panel")
          : undefined;
        if (
          !isUiMountReceipt(result) ||
          !validMountReceipt(result) ||
          result.owner.kind !== input.owner.kind ||
          result.owner.id !== input.owner.id ||
          result.contributionId !== input.contributionId ||
          result.binding.frameId !== input.frameId ||
          receiptKind !== requestedKind ||
          (requestedKind !== "panel" &&
            (result.contributionKind !== requestedKind ||
              result.placement !==
                (requestedKind === "menu" ? "main-menu" : "tool-context"))) ||
          (input.ownerVersion !== undefined &&
            result.binding.ownerVersion !== input.ownerVersion) ||
          (requestedKind === "tool_action" &&
            (!input.toolContext ||
              result.toolContext?.toolId !== input.toolContext.toolId ||
              result.toolContext?.version !== input.toolContext.version)) ||
          (requestedKind !== "tool_action" &&
            input.toolContext !== undefined &&
            input.toolContext !== null)
        ) {
          throw new HubDataError(
            "unknown",
            "Desktop service returned an invalid UI mount receipt.",
            "invalid_response",
            "ui.mount",
          );
        }
        return result;
      },
      request: async ({
        binding,
        call,
      }: {
        binding: UiAdapterMountBinding;
        call: UiCall;
      }) => {
        const result = await invokeUi<unknown>({
          type: "ui.request",
          binding,
          call,
        });
        if (
          !isPlainObject(result) ||
          result.kind !== "ui-result" ||
          result.contextId !== binding.contextId ||
          result.id !== call.id ||
          !("result" in result)
        ) {
          throw new HubDataError(
            "unknown",
            "Desktop service returned an invalid UI call result.",
            "invalid_response",
            "ui.request",
          );
        }
        return result as {
          kind: "ui-result";
          contextId: string;
          id: string;
          result: unknown;
        };
      },
      unmount: async ({ binding }) => {
        const result = await invokeUi<unknown>({ type: "ui.unmount", binding });
        if (
          !isPlainObject(result) ||
          result.kind !== "ui-unmounted" ||
          result.contextId !== binding.contextId ||
          result.closed !== true
        ) {
          throw new HubDataError(
            "unknown",
            "Desktop service returned an invalid UI unmount receipt.",
            "invalid_response",
            "ui.unmount",
          );
        }
        return result as {
          kind: "ui-unmounted";
          contextId: string;
          closed: true;
        };
      },
      subscribe: (listener) =>
        this.transport.listen<unknown>(desktopCommands.event, (payload) => {
          if (isUiBridgeEvent(payload)) listener(payload);
        }),
    };
  }

  async getSnapshot(): Promise<HubSnapshot> {
    try {
      const wire = await this.transport.invoke<DesktopSnapshotWire>(
        desktopCommands.snapshot,
      );
      return mapDesktopSnapshot(wire);
    } catch (error) {
      throw mapTauriError(error);
    }
  }

  async execute(operation: HubOperation): Promise<HubOperationResult> {
    try {
      const args = operationArgs(operation);
      const request = args.request;
      const receipt = await this.transport.invoke<unknown>(
        desktopCommands.execute,
        args,
      );
      if (!isHubExecuteReceipt(receipt))
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid operation receipt.",
          "invalid_response",
          request.type,
        );
      if (
        (request.type === "settings.update" &&
          receipt.kind !== "settings-updated") ||
        (request.type !== "settings.update" &&
          receipt.kind === "settings-updated") ||
        (request.type === "settings.set-language" &&
          (receipt.kind !== "language-updated" ||
            receipt.language !== request.language)) ||
        (request.type !== "settings.set-language" &&
          receipt.kind === "language-updated")
      ) {
        throw new HubDataError(
          "unknown",
          "Desktop service returned a receipt for a different operation kind.",
          "invalid_response",
          request.type,
        );
      }
      if (
        request.type === "tool.check-update" &&
        receipt.kind === "terminal" &&
        receipt.status === "completed" &&
        (!isHubUpdateChecked(receipt.output) ||
          receipt.output.toolId !== request.toolId)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid update-check result.",
          "invalid_response",
          request.type,
          receipt.operationId,
        );
      if (
        request.type === "catalog.refresh" &&
        receipt.kind === "terminal" &&
        receipt.status === "completed" &&
        (!isCatalogRefreshed(receipt.output) ||
          receipt.output.sourceId !== request.sourceId)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid catalog refresh result.",
          "invalid_response",
          request.type,
          receipt.operationId,
        );
      if (
        request.type === "catalog.source.add" &&
        receipt.kind === "terminal" &&
        receipt.status === "completed" &&
        !isCatalogSourceAdded(receipt.output)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid catalog source result.",
          "invalid_response",
          request.type,
          receipt.operationId,
        );
      if (
        request.type === "catalog.source.remove" &&
        receipt.kind === "terminal" &&
        receipt.status === "completed" &&
        (!isPlainObject(receipt.output) ||
          receipt.output.kind !== "catalog-source-removed" ||
          receipt.output.sourceId !== request.sourceId ||
          receipt.output.uninstalled !== false ||
          Object.keys(receipt.output).length !== 3)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid catalog removal result.",
          "invalid_response",
          request.type,
          receipt.operationId,
        );
      if (
        request.type === "catalog.set-preferences" &&
        receipt.kind === "terminal" &&
        receipt.status === "completed" &&
        (!isPlainObject(receipt.output) ||
          receipt.output.kind !== "catalog-preferences-updated" ||
          receipt.output.toolId !== request.toolId ||
          Object.keys(receipt.output).length !== 2)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid catalog preference result.",
          "invalid_response",
          request.type,
          receipt.operationId,
        );
      if (
        request.type === "plugin.settings.set" &&
        ((receipt.kind === "accepted" &&
          ((receipt.invocationId !== null &&
            receipt.invocationId !== undefined) ||
            receipt.cancellable !== false ||
            receipt.cancelReason !== "transaction-not-cancellable")) ||
          (receipt.kind === "terminal" &&
            receipt.status === "completed" &&
            (!isPluginSettingsUpdated(
              receipt.output,
              request.pluginId,
              request.contributionId,
            ) ||
              receipt.output.ownerVersion !== request.settings.ownerVersion ||
              receipt.output.revision !==
                request.settings.expectedRevision + 1)))
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an invalid plugin settings receipt.",
          "invalid_response",
          request.type,
          receipt.operationId,
        );
      const expectedImmediateKind =
        request.type === "tool.open-folder"
          ? "folder-open-requested"
          : request.type === "tool.set-run-source"
            ? "tool-run-source-updated"
            : request.type === "app.request-exit"
              ? "exit-confirmation"
              : request.type === "app.exit"
                ? "exit-ready"
                : request.type === "autostart.get" ||
                    request.type === "autostart.set"
                  ? "autostart-status"
                  : request.type === "credential.status" ||
                      request.type === "credential.save" ||
                      request.type === "credential.remove"
                    ? "credential-status"
                    : request.type === "settings.set-language"
                      ? "language-updated"
                      : request.type === "storage.usage"
                        ? "storage-usage"
                        : request.type === "catalog.get"
                          ? "catalog"
                          : undefined;
      if (expectedImmediateKind && receipt.kind !== expectedImmediateKind) {
        throw new HubDataError(
          "unknown",
          "Desktop service returned a receipt for a different operation kind.",
          "invalid_response",
          request.type,
        );
      }
      if (
        request.type === "tool.open-folder" &&
        receipt.kind === "folder-open-requested" &&
        (receipt.toolId !== request.toolId ||
          (request.folder !== undefined && receipt.folder !== request.folder))
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned a folder receipt for a different tool.",
          "invalid_response",
          request.type,
        );
      if (
        request.type === "tool.set-run-source" &&
        receipt.kind === "tool-run-source-updated" &&
        (receipt.toolId !== request.toolId ||
          receipt.runSource !== request.runSource)
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned a run-source receipt for a different tool or mode.",
          "invalid_response",
          request.type,
        );
      if (
        request.type === "app.exit" &&
        receipt.kind === "exit-ready" &&
        receipt.stopOwned !== request.stopOwned
      )
        throw new HubDataError(
          "unknown",
          "Desktop service returned an exit receipt for a different choice.",
          "invalid_response",
          request.type,
        );
      if (
        receipt.kind !== "refreshed" &&
        receipt.kind !== "settings-updated" &&
        receipt.kind !== "language-updated" &&
        receipt.kind !== "folder-open-requested" &&
        receipt.kind !== "tool-run-source-updated" &&
        receipt.kind !== "exit-confirmation" &&
        receipt.kind !== "exit-ready" &&
        receipt.kind !== "autostart-status" &&
        receipt.kind !== "credential-status" &&
        receipt.kind !== "storage-usage" &&
        receipt.kind !== "catalog"
      ) {
        const expectedId =
          "invocationId" in request
            ? request.invocationId
            : "operationId" in request
              ? request.operationId
              : undefined;
        if (!expectedId || receipt.operationId !== expectedId)
          throw new HubDataError(
            "unknown",
            "Desktop service returned a receipt for a different operation ID.",
            "invalid_response",
            request.type,
            receipt.operationId,
            receipt.invocationId ?? undefined,
          );
        if (
          "invocationId" in request &&
          receipt.invocationId !== undefined &&
          receipt.invocationId !== request.invocationId
        )
          throw new HubDataError(
            "unknown",
            "Desktop service returned a receipt for a different invocation ID.",
            "invalid_response",
            request.type,
            receipt.operationId,
            receipt.invocationId ?? undefined,
          );
      }
      return receipt;
    } catch (error) {
      throw mapTauriError(error);
    }
  }

  async subscribe(
    listener: Parameters<NonNullable<HubDataProvider["subscribe"]>>[0],
  ): Promise<() => void> {
    try {
      return await this.transport.listen(desktopCommands.event, (payload) => {
        if (isHubUiEvent(payload)) listener(payload);
      });
    } catch (error) {
      throw mapTauriError(error);
    }
  }
}

type UiAdapterMountBinding = UiMountReceipt["binding"];

function isUiMountReceipt(value: unknown): value is UiMountReceipt {
  return (
    isPlainObject(value) &&
    value.kind === "ui-mounted" &&
    isPlainObject(value.binding) &&
    isPlainObject(value.owner) &&
    Array.isArray(value.allowedMethods) &&
    Array.isArray(value.allowedCapabilities)
  );
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === "object" && !Array.isArray(value);
}

function isCatalogSourceAdded(value: unknown): value is {
  kind: "catalog-source-added";
  sourceId: string;
  revision: string;
  status: "not-refreshed";
} {
  return (
    isPlainObject(value) &&
    Object.keys(value).length === 4 &&
    value.kind === "catalog-source-added" &&
    isUuidV4(value.sourceId) &&
    isUuidV4(value.revision) &&
    value.status === "not-refreshed"
  );
}

function isUuidV4(value: unknown): value is string {
  return (
    typeof value === "string" &&
    /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(
      value,
    )
  );
}

export function isDesktopRuntime(): boolean {
  return isTauri();
}

export function mapTauriError(error: unknown): HubDataError {
  let decoded = error;
  if (typeof error === "string") {
    try {
      decoded = JSON.parse(error);
    } catch {
      decoded = error;
    }
  }
  const record =
    decoded && typeof decoded === "object"
      ? (decoded as Record<string, unknown>)
      : undefined;
  const code = typeof record?.code === "string" ? record.code : undefined;
  const operation =
    typeof record?.operation === "string" ? record.operation : undefined;
  const rpcCode =
    typeof record?.rpcCode === "number" ? record.rpcCode : undefined;
  const operationId =
    typeof record?.operationId === "string" ? record.operationId : undefined;
  const invocationId =
    typeof record?.invocationId === "string" ? record.invocationId : undefined;
  const message =
    typeof record?.message === "string"
      ? record.message
      : typeof decoded === "string"
        ? decoded
        : decoded instanceof Error
          ? decoded.message
          : "Desktop service request failed.";
  const normalized = `${code ?? ""} ${message}`.toLocaleLowerCase();
  const kind: HubDataError["kind"] =
    code === "cancelled" || rpcCode === -32005
      ? "cancelled"
      : code === "offline" || code === "timeout" || rpcCode === -32004
        ? "offline"
        : code === "permission" ||
            code === "signature_error" ||
            rpcCode === -32003 ||
            normalized.includes("forbidden") ||
            normalized.includes("unauthorized")
          ? "permission"
          : code === "not_found" || normalized.includes("not found")
            ? "not-found"
            : code === "invalid_input" || normalized.includes("invalid input")
              ? "invalid-input"
              : code === "conflict" || normalized.includes("conflict")
                ? "conflict"
                : code === "storage_error"
                  ? "storage"
                  : code === "unavailable" ||
                      normalized.includes("not registered") ||
                      normalized.includes("unknown command") ||
                      normalized.includes("hub_ui_")
                    ? "unavailable"
                    : "unknown";
  return new HubDataError(
    kind,
    message,
    code,
    operation,
    operationId,
    invocationId,
  );
}

export async function createHubDataProvider(): Promise<HubDataProvider> {
  if (!isDesktopRuntime()) {
    const { demoProvider } = await import("./demo-provider.js");
    return demoProvider;
  }
  return new TauriHubProvider();
}
