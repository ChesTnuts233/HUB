import type { HubOperation, HubPluginSettings } from "./model.js";
import type { OperationActivity } from "./operation-state.js";

/** 使用显式读取所得的版本、修订与完整Schema构造CAS写请求。 */
export function pluginSettingsSetOperation(
  pluginId: string,
  contributionId: string,
  loaded: HubPluginSettings,
  value: Record<string, unknown>,
): HubOperation {
  return {
    type: "plugin.settings.set",
    pluginId,
    contributionId,
    settings: {
      ownerVersion: loaded.ownerVersion,
      expectedRevision: loaded.revision,
      expectedSchema: loaded.schema,
      value,
    },
  };
}

/** 超时/离线/修订或Schema冲突后，先由用户显式读取再允许重试。 */
export function pluginSettingsNeedsExplicitRead(
  activity: OperationActivity | undefined,
): boolean {
  if (!activity) return false;
  if (activity.status === "unknown") return true;
  return (
    activity.status === "failed" &&
    [
      "conflict",
      "invalid_input",
      "offline",
      "timeout",
      "invalid_response",
      "storage_error",
    ].includes(activity.error?.code ?? "")
  );
}
