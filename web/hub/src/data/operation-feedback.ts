import type { OperationActivity } from "./operation-state.js";

export interface OperationFeedbackNotice {
  title: string;
  body: string;
  tone?: "info" | "warning" | "danger";
  operationId?: string;
}

export async function runOperationRequest<Receipt>({
  execute,
  refresh,
  onReceipt,
  onExecuteFailure,
  onRefreshFailure,
}: {
  execute: () => Promise<Receipt>;
  refresh: () => Promise<unknown>;
  onReceipt: (receipt: Receipt) => void;
  onExecuteFailure: (error: unknown) => void;
  onRefreshFailure: (error: unknown) => void;
}): Promise<void> {
  let receipt: Receipt;
  try {
    receipt = await execute();
  } catch (error) {
    onExecuteFailure(error);
    return;
  }
  onReceipt(receipt);
  try {
    await refresh();
  } catch (error) {
    onRefreshFailure(error);
  }
}

export type FeedbackCopyKey =
  | "cancelRequestAccepted"
  | "cancelRequestBody"
  | "operationComplete"
  | "operationRefreshed"
  | "operationCancelled"
  | "operationCancelledBody"
  | "operationFailed"
  | "operationFailedBody"
  | "operationOutcomeUnknown"
  | "operationOutcomeUnknownBody"
  | "catalogRefreshErrorSaved";

export function resolveOperationFeedbackNotice(
  notice: OperationFeedbackNotice | null,
  activities: Record<string, OperationActivity>,
  copy: (key: FeedbackCopyKey) => string,
): OperationFeedbackNotice | null {
  const activity = notice?.operationId
    ? activities[notice.operationId]
    : undefined;
  if (!notice?.operationId || !activity) return notice;
  switch (activity.status) {
    case "cancel-requested":
      return {
        ...notice,
        title: copy("cancelRequestAccepted"),
        body: copy("cancelRequestBody"),
        tone: "warning",
      };
    case "completed":
      if (
        activity.type === "catalog.refresh" &&
        isPersistedCatalogError(activity.output)
      )
        return {
          ...notice,
          title: copy("operationComplete"),
          body: copy("catalogRefreshErrorSaved"),
          tone: "warning",
        };
      return {
        ...notice,
        title: copy("operationComplete"),
        body: copy("operationRefreshed"),
        tone: "info",
      };
    case "failed":
      return {
        ...notice,
        title: copy("operationFailed"),
        body: activity.error?.message ?? copy("operationFailedBody"),
        tone: "danger",
      };
    case "cancelled":
      return {
        ...notice,
        title: copy("operationCancelled"),
        body: copy("operationCancelledBody"),
        tone: "info",
      };
    case "unknown":
      if (activity.submitting) return notice;
      return {
        ...notice,
        title: copy("operationOutcomeUnknown"),
        body: copy("operationOutcomeUnknownBody"),
        tone: "warning",
      };
    default:
      return notice;
  }
}

function isPersistedCatalogError(output: unknown): boolean {
  return (
    typeof output === "object" &&
    output !== null &&
    "kind" in output &&
    output.kind === "catalog-refreshed" &&
    "status" in output &&
    output.status === "error"
  );
}

export function hasSettledOperationState(
  activity: OperationActivity | undefined,
): boolean {
  return Boolean(
    activity &&
    !(activity.status === "unknown" && activity.submitting) &&
    ["completed", "failed", "cancelled", "unknown"].includes(activity.status),
  );
}

export function mayUpdateOperationNotice(
  notice: OperationFeedbackNotice | null,
  operationId: string,
): boolean {
  return notice?.operationId === operationId;
}
