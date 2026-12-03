import type { HubPluginSettings } from "./model.js";

export interface PluginSettingsIdentity {
  provider: object;
  sessionId: string;
  pluginId: string;
  pluginVersion: string;
  contributionId: string;
  contributionPresent: boolean;
}

export interface PluginSettingsReadToken {
  readonly identityGeneration: number;
  readonly requestId: number;
  readonly editGeneration: number;
  readonly identity: PluginSettingsIdentity;
}

export interface PluginSettingsSaveToken {
  readonly identityGeneration: number;
  readonly editGeneration: number;
  readonly identity: PluginSettingsIdentity;
}

export type PluginSettingsReadOutcome =
  | { status: "applied"; value: HubPluginSettings }
  | { status: "stale" }
  | { status: "failed"; error: unknown };

/** 组件使用的身份、读取和草稿代际围栏；只保存普通设置元数据，不复制配置值。 */
export class PluginSettingsEditorGuard {
  private identity?: PluginSettingsIdentity;
  private loadedIdentity?: PluginSettingsIdentity;
  private identityGeneration = 0;
  private requestId = 0;
  private editGeneration = 0;
  private dirty = false;
  private active = true;
  loadedRevision?: number;
  loadedOwnerVersion?: string;

  updateIdentity(next: PluginSettingsIdentity): boolean {
    if (sameIdentity(this.identity, next)) return false;
    this.identity = next;
    this.identityGeneration += 1;
    this.requestId += 1;
    return true;
  }

  activate(): void {
    this.active = true;
  }

  invalidate(): void {
    this.active = false;
    this.identityGeneration += 1;
    this.requestId += 1;
  }

  beginRead(): PluginSettingsReadToken | undefined {
    if (!this.active || !this.identity) return undefined;
    return {
      identityGeneration: this.identityGeneration,
      requestId: ++this.requestId,
      editGeneration: this.editGeneration,
      identity: this.identity,
    };
  }

  canPublishRead(token: PluginSettingsReadToken): boolean {
    return Boolean(
      this.active &&
      this.identity?.contributionPresent === true &&
      this.identity &&
      token.identityGeneration === this.identityGeneration &&
      token.requestId === this.requestId &&
      token.editGeneration === this.editGeneration &&
      sameIdentity(token.identity, this.identity),
    );
  }

  applyRead(
    token: PluginSettingsReadToken,
    result: HubPluginSettings,
  ): boolean {
    if (!this.canPublishRead(token) || !matchesResult(token.identity, result))
      return false;
    this.loadedIdentity = token.identity;
    this.loadedRevision = result.revision;
    this.loadedOwnerVersion = result.ownerVersion;
    this.dirty = false;
    return true;
  }

  markEdited(): void {
    this.editGeneration += 1;
    this.dirty = true;
  }

  markClean(): void {
    this.dirty = false;
  }

  isDirty(): boolean {
    return this.dirty;
  }

  isIdentityCurrent(): boolean {
    return Boolean(
      this.active &&
      this.identity &&
      this.loadedIdentity &&
      sameIdentity(this.identity, this.loadedIdentity) &&
      this.loadedOwnerVersion === this.identity.pluginVersion,
    );
  }

  beginSave(): PluginSettingsSaveToken | undefined {
    if (!this.isIdentityCurrent() || !this.identity) return undefined;
    return {
      identityGeneration: this.identityGeneration,
      editGeneration: this.editGeneration,
      identity: this.identity,
    };
  }

  canAutoVerify(token: PluginSettingsSaveToken): boolean {
    return Boolean(
      this.isIdentityCurrent() &&
      token.identityGeneration === this.identityGeneration &&
      token.editGeneration === this.editGeneration &&
      this.identity &&
      sameIdentity(token.identity, this.identity),
    );
  }

  matchesCurrent(
    token: PluginSettingsReadToken | PluginSettingsSaveToken,
  ): boolean {
    return Boolean(
      this.active &&
      this.identity &&
      token.identityGeneration === this.identityGeneration &&
      (!("requestId" in token) || token.requestId === this.requestId) &&
      sameIdentity(token.identity, this.identity),
    );
  }
}

/** 面板使用的单次读取边界；旧身份/旧草稿响应统一成为 stale，不发布值。 */
export async function readPluginSettingsForEditor(
  guard: PluginSettingsEditorGuard,
  token: PluginSettingsReadToken,
  read: () => Promise<HubPluginSettings>,
): Promise<PluginSettingsReadOutcome> {
  try {
    const value = await read();
    return guard.applyRead(token, value)
      ? { status: "applied", value }
      : { status: "stale" };
  } catch (error) {
    return guard.matchesCurrent(token)
      ? { status: "failed", error }
      : { status: "stale" };
  }
}

export function pluginSettingsSelectionDecision(
  dirty: boolean,
  confirmedDiscard: boolean,
): "confirm" | "apply" {
  return dirty && !confirmedDiscard ? "confirm" : "apply";
}

function matchesResult(
  identity: PluginSettingsIdentity,
  result: HubPluginSettings,
): boolean {
  return (
    identity.contributionPresent &&
    result.pluginId === identity.pluginId &&
    result.contributionId === identity.contributionId &&
    result.ownerVersion === identity.pluginVersion
  );
}

function sameIdentity(
  left: PluginSettingsIdentity | undefined,
  right: PluginSettingsIdentity | undefined,
): boolean {
  return Boolean(
    left &&
    right &&
    left.provider === right.provider &&
    left.sessionId === right.sessionId &&
    left.pluginId === right.pluginId &&
    left.pluginVersion === right.pluginVersion &&
    left.contributionId === right.contributionId &&
    left.contributionPresent === right.contributionPresent,
  );
}
