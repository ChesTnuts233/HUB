import {
  HubDataError,
  type HubExecuteReceipt,
  type HubOperation,
} from "./model.js";

export type HubSystemAction = Extract<
  HubOperation,
  {
    type:
      | "autostart.get"
      | "autostart.set"
      | "credential.status"
      | "credential.save"
      | "credential.remove";
  }
>;

export interface SystemActionViewState {
  pending: boolean;
  outcomeUnknown: boolean;
  value: boolean | null;
  errorCode?: string;
}

export const emptySystemActionViewState: SystemActionViewState = {
  pending: false,
  outcomeUnknown: false,
  value: null,
};

export const AUTOSTART_ACTION_TIMEOUT_MS = 20_000;
export const CREDENTIAL_ACTION_TIMEOUT_MS = 40_000;

export function isGitHubRepositoryUrl(value: string): boolean {
  return /^https:\/\/github\.com\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+\/?$/.test(
    value.trim(),
  );
}

export function isVisibleGitHubToken(value: string): boolean {
  return /^[\x21-\x7e]{1,16384}$/.test(value);
}

export function dispatchCredentialSave({
  repository,
  token,
  available,
  allowWrite,
  clearToken,
  submit,
}: {
  repository: string;
  token: string;
  available: boolean;
  allowWrite: boolean;
  clearToken: () => void;
  submit: (
    operation: Extract<HubSystemAction, { type: "credential.save" }>,
  ) => void;
}): boolean {
  if (
    !available ||
    !allowWrite ||
    !isGitHubRepositoryUrl(repository) ||
    !isVisibleGitHubToken(token)
  )
    return false;
  const operation = {
    type: "credential.save" as const,
    repository: repository.trim(),
    token,
  };
  clearToken();
  submit(operation);
  return true;
}

export function systemActionKey(operation: HubSystemAction): string {
  if (operation.type === "autostart.get" || operation.type === "autostart.set")
    return "autostart";
  const prefix = "https://github.com/";
  const repository = operation.repository.trim();
  const path = (
    repository.startsWith(prefix) ? repository.slice(prefix.length) : repository
  )
    .replace(/^\/+|\/+$/g, "")
    .replace(/(?:\.git)+$/, "");
  return "credential:https://api.github.com/repos/" + path;
}

export function systemActionBlockReason(
  operation: HubSystemAction,
  state: SystemActionViewState,
  pendingKeys: ReadonlySet<string>,
): "pending" | "outcome-unknown" | null {
  if (pendingKeys.has(systemActionKey(operation)) || state.pending)
    return "pending";
  if (isSystemActionWrite(operation) && state.outcomeUnknown)
    return "outcome-unknown";
  return null;
}

export function systemActionTimeoutMs(operation: HubSystemAction): number {
  return operation.type.startsWith("autostart.")
    ? AUTOSTART_ACTION_TIMEOUT_MS
    : CREDENTIAL_ACTION_TIMEOUT_MS;
}

export function isSystemStatusQuery(operation: HubSystemAction): boolean {
  return (
    operation.type === "autostart.get" || operation.type === "credential.status"
  );
}

export function isSystemActionWrite(operation: HubSystemAction): boolean {
  return !isSystemStatusQuery(operation);
}

export function isSystemActionAvailable(
  operationType: HubSystemAction["type"],
  capabilities: readonly string[],
): boolean {
  return capabilities.includes(operationType);
}

export function systemActionReceiptMatches(
  operation: HubSystemAction,
  receipt: HubExecuteReceipt,
): boolean {
  if (operation.type.startsWith("autostart.")) {
    return (
      receipt.kind === "autostart-status" &&
      receipt.available === true &&
      (operation.type !== "autostart.set" ||
        receipt.enabled === operation.enabled)
    );
  }
  return (
    receipt.kind === "credential-status" &&
    (operation.type === "credential.status" ||
      receipt.present === (operation.type === "credential.save"))
  );
}

/** 仅对当前即时请求设显示预算；超时表示结果未知，不取消底层系统操作。 */
export async function runSystemActionRequest({
  operation,
  execute,
  onReceipt,
  onError,
  onOutcomeUnknown,
  onSettled,
  schedule = globalThis.setTimeout,
  cancel = globalThis.clearTimeout,
}: {
  operation: HubSystemAction;
  execute: () => Promise<HubExecuteReceipt>;
  onReceipt: (receipt: HubExecuteReceipt) => void;
  onError: (error: HubDataError) => void;
  onOutcomeUnknown: (error: HubDataError) => void;
  onSettled: () => void;
  schedule?: typeof globalThis.setTimeout;
  cancel?: typeof globalThis.clearTimeout;
}): Promise<void> {
  let timer: ReturnType<typeof globalThis.setTimeout> | undefined;
  const timeout = new Promise<never>((_resolve, reject) => {
    timer = schedule(
      () =>
        reject(
          new HubDataError(
            "offline",
            "The system setting request exceeded its wait budget; query its status before retrying.",
            "timeout",
            operation.type,
          ),
        ),
      systemActionTimeoutMs(operation),
    );
  });

  try {
    const receipt = await Promise.race([execute(), timeout]);
    if (!systemActionReceiptMatches(operation, receipt))
      throw new HubDataError(
        "unknown",
        "Desktop service returned a receipt inconsistent with the system action.",
        "invalid_response",
        operation.type,
      );
    onReceipt(receipt);
  } catch (error) {
    const mapped =
      error instanceof HubDataError
        ? error
        : new HubDataError(
            "unknown",
            error instanceof Error ? error.message : String(error),
            "operation_failed",
            operation.type,
          );
    if (
      mapped.code === "timeout" ||
      mapped.code === "storage_error" ||
      (isSystemActionWrite(operation) && mapped.code === "invalid_response")
    )
      onOutcomeUnknown(mapped);
    else onError(mapped);
  } finally {
    if (timer !== undefined) cancel(timer);
    onSettled();
  }
}
