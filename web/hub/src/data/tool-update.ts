import type { HubTool, HubUpdateCheck } from "./model.js";

export type ToolUpdateDisplayStatus =
  HubUpdateCheck["status"] | "unavailable" | "not-reported";

export interface ToolUpdatePresentation {
  status: ToolUpdateDisplayStatus;
  availability: "available" | "current" | "unknown";
  errorCode?: string;
}

/** 仅在呈现时按过期时间降级，不触发网络请求或修改provider快照。 */
export function toolUpdatePresentation(
  tool: Pick<HubTool, "latestVersion" | "updateAvailable" | "updateCheck">,
  capabilityAvailable: boolean,
  now = Date.now(),
): ToolUpdatePresentation {
  if (!capabilityAvailable)
    return { status: "unavailable", availability: "unknown" };
  const check = tool.updateCheck;
  if (
    !check ||
    (typeof tool.updateAvailable !== "boolean" && tool.updateAvailable !== null)
  )
    return { status: "not-reported", availability: "unknown" };
  const expired = check.expiresAt !== null && check.expiresAt <= now;
  const status = expired ? "stale" : check.status;
  return {
    status,
    availability:
      status === "available"
        ? "available"
        : status === "current"
          ? "current"
          : "unknown",
    ...(status === "error" && check.error
      ? { errorCode: check.error.code }
      : {}),
  };
}

/** 生成工具更新检查身份指纹，同一会话与来源不变时不重复触发后台自动检查。 */
export function autoUpdateIdentityKey(
  tool: Pick<HubTool, "id" | "version" | "source">,
): string {
  return `${tool.id}@${tool.version}@${tool.source?.kind ?? ""}@${tool.source?.location ?? ""}@${tool.source?.revision ?? ""}`;
}

/** 筛选连接就绪后应在后台自动静默检查更新的已安装工具 ID 列表。 */
export function selectAutoUpdateCheckToolIds(
  tools: readonly HubTool[],
  capabilityAvailable: boolean,
  busyToolIds: ReadonlySet<string>,
  checkedIdentityKeys: ReadonlySet<string>,
  now = Date.now(),
): string[] {
  if (!capabilityAvailable) return [];
  const candidates: string[] = [];
  for (const tool of tools) {
    if (tool.state === "available" || tool.hasRelease === false) continue;
    const sourceKind = tool.source?.kind;
    if (sourceKind !== "local" && sourceKind !== "github") continue;
    if (busyToolIds.has(tool.id)) continue;
    const presentation = toolUpdatePresentation(tool, capabilityAvailable, now);
    if (
      presentation.status !== "not-checked" &&
      presentation.status !== "stale"
    )
      continue;
    if (
      presentation.status === "not-checked" &&
      checkedIdentityKeys.has(autoUpdateIdentityKey(tool))
    )
      continue;
    candidates.push(tool.id);
  }
  return candidates;
}
