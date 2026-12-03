import type { HubSettings } from "./model.js";

const logLevels = ["trace", "debug", "info", "warn", "error", "off"] as const;

export type SettingsDraft = {
  logLevel: string;
  idleTimeoutMs: string;
};

export type SettingsDraftResult =
  | {
      ok: true;
      settings: {
        logLevel?: (typeof logLevels)[number];
        idleTimeoutMs?: number;
      };
    }
  | { ok: false; issue: "idle-timeout" | "log-level" | "no-changes" };

export function settingsPatchFromDraft(
  current: Pick<HubSettings, "configuredLogLevel" | "idleTimeoutMs">,
  draft: SettingsDraft,
): SettingsDraftResult {
  const settings: Extract<SettingsDraftResult, { ok: true }>["settings"] = {};
  if (draft.logLevel !== (current.configuredLogLevel ?? "")) {
    if (!logLevels.includes(draft.logLevel as (typeof logLevels)[number])) {
      return { ok: false, issue: "log-level" };
    }
    settings.logLevel = draft.logLevel as (typeof logLevels)[number];
  }

  const savedTimeout =
    current.idleTimeoutMs === undefined ? "" : String(current.idleTimeoutMs);
  if (draft.idleTimeoutMs !== savedTimeout) {
    const timeout = Number(draft.idleTimeoutMs);
    if (
      draft.idleTimeoutMs === "" ||
      !Number.isInteger(timeout) ||
      timeout < 1 ||
      timeout > 86_400_000
    ) {
      return { ok: false, issue: "idle-timeout" };
    }
    settings.idleTimeoutMs = timeout;
  }

  if (Object.keys(settings).length === 0) {
    return { ok: false, issue: "no-changes" };
  }
  return { ok: true, settings };
}
