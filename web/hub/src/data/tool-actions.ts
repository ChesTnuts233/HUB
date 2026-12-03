import type { HubInstallSourceKind, HubOperation, HubTool } from "./model.js";

const LAUNCH_CAPABILITY_NAMES = ["open", "launch", "ui.open", "show"] as const;
const PREFERRED_ENUM_ACTIONS = [
  "home",
  "open",
  "new",
  "default",
  "main",
  "demo",
] as const;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function extraRequiredForCandidate(
  schema: Record<string, unknown>,
  propName: string,
  candidateValue: unknown,
): string[] {
  const allOf = Array.isArray(schema.allOf) ? schema.allOf : [];
  const extra: string[] = [];
  for (const rule of allOf) {
    if (!isRecord(rule) || !isRecord(rule.if) || !isRecord(rule.then)) continue;
    const ifProps = isRecord(rule.if.properties) ? rule.if.properties : null;
    const cond =
      ifProps && isRecord(ifProps[propName]) ? ifProps[propName] : null;
    if (!cond) continue;
    const matchesConst = "const" in cond && cond.const === candidateValue;
    const matchesEnum =
      Array.isArray(cond.enum) && cond.enum.includes(candidateValue);
    if (matchesConst || matchesEnum) {
      const req = Array.isArray(rule.then.required) ? rule.then.required : [];
      for (const item of req) {
        if (typeof item === "string") extra.push(item);
      }
    }
  }
  return extra;
}

/** 根据 JSON Schema 推导无需用户填写即可直接唤起界面的安全默认入参。 */
export function buildDefaultLaunchInput(
  rawSchema: unknown,
): Record<string, unknown> | null {
  if (!isRecord(rawSchema)) return {};
  const required = Array.isArray(rawSchema.required)
    ? rawSchema.required.filter((k): k is string => typeof k === "string")
    : [];
  if (required.length === 0) return {};
  const properties = isRecord(rawSchema.properties) ? rawSchema.properties : {};
  const result: Record<string, unknown> = {};

  for (const key of required) {
    const prop = properties[key];
    if (!isRecord(prop)) return null;
    if ("default" in prop && prop.default !== undefined) {
      result[key] = prop.default;
      continue;
    }
    if ("const" in prop && prop.const !== undefined) {
      result[key] = prop.const;
      continue;
    }
    if (Array.isArray(prop.enum) && prop.enum.length > 0) {
      const stringCandidates = prop.enum.filter(
        (v): v is string => typeof v === "string",
      );
      const ordered = [
        ...PREFERRED_ENUM_ACTIONS.filter((pref) =>
          stringCandidates.includes(pref),
        ),
        ...prop.enum.filter(
          (v) =>
            typeof v !== "string" ||
            !PREFERRED_ENUM_ACTIONS.includes(
              v as (typeof PREFERRED_ENUM_ACTIONS)[number],
            ),
        ),
      ];
      const safe = ordered.find((candidate) => {
        const extraReq = extraRequiredForCandidate(rawSchema, key, candidate);
        return extraReq.every((dep) => required.includes(dep));
      });
      if (safe !== undefined) {
        result[key] = safe;
        continue;
      }
    }
    return null;
  }
  return result;
}

/**
 * 为工具卡片点击或详情页「启动」选择最佳启动动作：
 * 若工具提供可直接无参/默认入参唤起窗口的 `open`/`launch` 能力则优先调用该能力打开界面，否则回退启动后台进程。
 */
export function launchOperationFor(tool: HubTool): HubOperation {
  for (const targetName of LAUNCH_CAPABILITY_NAMES) {
    const capability = tool.capabilities.find(
      (item) => item.name === targetName,
    );
    if (!capability) continue;
    const input = buildDefaultLaunchInput(capability.inputSchema);
    if (input !== null) {
      return {
        type: "tool.invoke",
        capability: `${tool.id}.${capability.name}`,
        input,
      };
    }
  }
  return { type: "tool.start", toolId: tool.id };
}

export function upgradeOperationFor(tool: HubTool): HubOperation {
  return { type: "tool.upgrade", toolId: tool.id };
}

export function rollbackOperationFor(tool: HubTool): HubOperation {
  return { type: "tool.rollback", toolId: tool.id };
}

export function canUpgradeFromSource(
  tool: HubTool,
  installSources: HubInstallSourceKind[],
  canAttempt: (operation: HubOperation) => boolean,
): boolean {
  const source = tool.source;
  if (
    tool.state === "available" ||
    tool.canUpgrade !== true ||
    !source ||
    (source.kind !== "local" && source.kind !== "github") ||
    !source.location?.trim() ||
    !installSources.includes(source.kind)
  )
    return false;
  return canAttempt(upgradeOperationFor(tool));
}

export function hasRollbackVersion(tool: HubTool): boolean {
  const versions = tool.installedVersions ?? [];
  return (
    versions.some((version) => version.current) &&
    versions.some((version) => !version.current)
  );
}
