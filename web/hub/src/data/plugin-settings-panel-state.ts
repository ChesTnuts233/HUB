import { pluginSettingsSelectionDecision } from "./plugin-settings-editor.js";

export interface PluginSettingsContributionDescriptor {
  id: string;
  title: string;
}

export interface PluginSettingsPanelState {
  openId: string | null;
  openedContribution: PluginSettingsContributionDescriptor | null;
  dirtyContributionId: string | null;
  pendingSelection: string | null | undefined;
}

export interface PluginSettingsPanelView {
  items: PluginSettingsContributionDescriptor[];
  contribution?: PluginSettingsContributionDescriptor;
  contributionPresent: boolean;
  descriptorsUnknown: boolean;
}

export function emptyPluginSettingsPanelState(): PluginSettingsPanelState {
  return {
    openId: null,
    openedContribution: null,
    dirtyContributionId: null,
    pendingSelection: undefined,
  };
}

export function resolvePluginSettingsPanelView(
  state: PluginSettingsPanelState,
  descriptors: PluginSettingsContributionDescriptor[] | undefined,
): PluginSettingsPanelView {
  const items = descriptors ?? [];
  const listed = items.find((item) => item.id === state.openId);
  return {
    items,
    contribution:
      listed ??
      (state.openedContribution?.id === state.openId
        ? state.openedContribution
        : undefined),
    contributionPresent: listed !== undefined,
    descriptorsUnknown: descriptors === undefined,
  };
}

export function requestPluginSettingsSelection(
  state: PluginSettingsPanelState,
  nextId: string | null,
  descriptors: PluginSettingsContributionDescriptor[] | undefined,
): PluginSettingsPanelState {
  if (
    state.openId !== null &&
    state.dirtyContributionId === state.openId &&
    pluginSettingsSelectionDecision(true, false) === "confirm"
  ) {
    return { ...state, pendingSelection: nextId };
  }
  return selectionApplied(state, nextId, descriptors);
}

export function updatePluginSettingsPanelDirty(
  state: PluginSettingsPanelState,
  contributionId: string,
  dirty: boolean,
): PluginSettingsPanelState {
  if (state.openId !== contributionId) return state;
  return {
    ...state,
    dirtyContributionId: dirty ? contributionId : null,
  };
}

export function settlePluginSettingsDiscard(
  state: PluginSettingsPanelState,
  discard: boolean,
  descriptors: PluginSettingsContributionDescriptor[] | undefined,
): PluginSettingsPanelState {
  if (state.pendingSelection === undefined) return state;
  if (!discard) return { ...state, pendingSelection: undefined };
  return selectionApplied(state, state.pendingSelection, descriptors);
}

function selectionApplied(
  state: PluginSettingsPanelState,
  nextId: string | null,
  descriptors: PluginSettingsContributionDescriptor[] | undefined,
): PluginSettingsPanelState {
  return {
    openId: nextId,
    openedContribution: nextId
      ? (descriptors?.find((item) => item.id === nextId) ?? null)
      : null,
    dirtyContributionId: null,
    pendingSelection: undefined,
  };
}
