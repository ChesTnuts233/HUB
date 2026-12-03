import type { HubDataProvider, HubSnapshot, HubTool } from "./model.js";

export interface RuntimeVersionSelection {
  snapshot: HubSnapshot;
  currentSnapshot: HubSnapshot;
  provider: HubDataProvider;
  currentProvider: HubDataProvider;
  providerMode: "loading" | "demo" | "desktop" | "unavailable";
  selectedToolId: string;
  tool?: HubTool;
}

/** 仅显示当前connected snapshot中由native资源观测报告的运行版本。 */
export function selectCurrentRuntimeVersion(
  selection: RuntimeVersionSelection,
): string | null {
  const {
    snapshot,
    currentSnapshot,
    provider,
    currentProvider,
    providerMode,
    selectedToolId,
    tool,
  } = selection;
  if (
    snapshot !== currentSnapshot ||
    provider !== currentProvider ||
    providerMode !== "desktop" ||
    provider.source !== "desktop" ||
    snapshot.status !== "connected" ||
    !snapshot.settings.resourceMonitoring?.supported ||
    !selectedToolId ||
    !tool ||
    tool.id !== selectedToolId ||
    !snapshot.connectedToolIds.includes(selectedToolId) ||
    snapshot.tools.find((candidate) => candidate.id === selectedToolId) !== tool
  )
    return null;

  const observation = tool.resources;
  if (
    !observation ||
    (observation.state !== "available" && observation.state !== "warming-up") ||
    (observation.reason !== null &&
      observation.reason !== "cpu-needs-two-samples") ||
    typeof observation.ownerVersion !== "string" ||
    observation.ownerVersion.length === 0 ||
    typeof observation.runtimeId !== "string" ||
    observation.runtimeId.length === 0 ||
    typeof observation.processId !== "number" ||
    !Number.isSafeInteger(observation.processId) ||
    observation.processId <= 0 ||
    typeof observation.sampledAtMs !== "number" ||
    !Number.isSafeInteger(observation.sampledAtMs) ||
    observation.sampledAtMs <= 0
  )
    return null;

  return observation.ownerVersion;
}
