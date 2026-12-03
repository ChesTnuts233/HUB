import {
  HubDataError,
  type HubExecuteReceipt,
  type HubOperation,
} from "./model.js";

export const EXIT_WAIT_NOTICE_MS = 150_000;

export interface ExitConfirmation {
  ownership: string;
  canStop: boolean;
}

export interface ExitEventCursor {
  sessionId: string;
  sequence: number;
}

export type ExitChoice = { stopOwned: false } | { stopOwned: true };

export function readExitConfirmation(value: unknown): ExitConfirmation | null {
  if (!value || typeof value !== "object") return null;
  const record = value as Record<string, unknown>;
  if (
    typeof record.ownership !== "string" ||
    typeof record.canStop !== "boolean"
  )
    return null;
  return { ownership: record.ownership, canStop: record.canStop };
}

/** 只把新 session/sequence 的真实退出事件交给确认 UI。 */
export function readNewExitConfirmationEvent(
  value: unknown,
  cursor: ExitEventCursor | null,
): { confirmation: ExitConfirmation; cursor: ExitEventCursor } | null {
  if (!value || typeof value !== "object") return null;
  const event = value as Record<string, unknown>;
  if (
    event.type !== "app.exit-requested" ||
    typeof event.sessionId !== "string" ||
    event.sessionId.length === 0 ||
    !Number.isSafeInteger(event.sequence) ||
    Number(event.sequence) < 1
  )
    return null;
  const nextCursor = {
    sessionId: event.sessionId,
    sequence: Number(event.sequence),
  };
  if (
    cursor &&
    cursor.sessionId === nextCursor.sessionId &&
    nextCursor.sequence <= cursor.sequence
  )
    return null;
  const confirmation = readExitConfirmation(event);
  return confirmation ? { confirmation, cursor: nextCursor } : null;
}

/** reused/unknown owner never receives the stop-owned action. */
export function exitChoices(confirmation: ExitConfirmation): ExitChoice[] {
  return confirmation.canStop
    ? [{ stopOwned: false }, { stopOwned: true }]
    : [{ stopOwned: false }];
}

export function isAllowedDuringExit(operation: HubOperation): boolean {
  return (
    operation.type === "snapshot.refresh" ||
    operation.type === "storage.usage" ||
    operation.type === "call.cancel" ||
    operation.type === "call.logs"
  );
}

export async function runExitConfirmationRequest({
  execute,
  onConfirmation,
  onError,
}: {
  execute: () => Promise<HubExecuteReceipt>;
  onConfirmation: (confirmation: ExitConfirmation) => void;
  onError: (error: unknown) => void;
}): Promise<void> {
  try {
    const receipt = await execute();
    const confirmation =
      receipt.kind === "exit-confirmation"
        ? readExitConfirmation(receipt)
        : null;
    if (!confirmation) {
      throw new HubDataError(
        "unknown",
        "Desktop service returned an invalid exit confirmation.",
        "invalid_response",
        "app.request-exit",
      );
    }
    onConfirmation(confirmation);
  } catch (error) {
    onError(error);
  }
}

export async function runExitPreparationRequest({
  execute,
  stopOwned,
  onStillWaiting,
  onReady,
  onError,
  onSettled,
  schedule = globalThis.setTimeout,
  cancel = globalThis.clearTimeout,
}: {
  execute: () => Promise<HubExecuteReceipt>;
  stopOwned: boolean;
  onStillWaiting: () => void;
  onReady: () => void;
  onError: (error: unknown) => void;
  onSettled: () => void;
  schedule?: typeof globalThis.setTimeout;
  cancel?: typeof globalThis.clearTimeout;
}): Promise<void> {
  const timer = schedule(onStillWaiting, EXIT_WAIT_NOTICE_MS);
  try {
    const receipt = await execute();
    if (receipt.kind !== "exit-ready" || receipt.stopOwned !== stopOwned) {
      throw new HubDataError(
        "unknown",
        "Desktop service returned an invalid exit-ready receipt.",
        "invalid_response",
        "app.exit",
      );
    }
    onReady();
  } catch (error) {
    onError(error);
  } finally {
    cancel(timer);
    onSettled();
  }
}
