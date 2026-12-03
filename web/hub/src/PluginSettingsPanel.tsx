import { useEffect, useRef, useState } from "react";
import { Button, Notice, SchemaForm } from "@hub/ui";
import { isPluginSettingsUpdated } from "./data/desktop-contract.js";
import type {
  HubDataProvider,
  HubOperation,
  HubPlugin,
  HubPluginSettings,
} from "./data/model.js";
import {
  findPendingOperationForTarget,
  type OperationStore,
} from "./data/operation-state.js";
import {
  PluginSettingsEditorGuard,
  readPluginSettingsForEditor,
} from "./data/plugin-settings-editor.js";
import {
  emptyPluginSettingsPanelState,
  requestPluginSettingsSelection,
  resolvePluginSettingsPanelView,
  settlePluginSettingsDiscard,
  updatePluginSettingsPanelDirty,
} from "./data/plugin-settings-panel-state.js";
import {
  pluginSettingsNeedsExplicitRead,
  pluginSettingsSetOperation,
} from "./data/plugin-settings.js";
import { schemaValidationMessage, type CopyKey } from "./i18n.js";

export function PluginSettingsPanel({
  plugin,
  sessionId,
  provider,
  operationStore,
  canGet,
  canSet,
  canAttempt,
  onAttempt,
  t,
  language,
}: {
  plugin: HubPlugin;
  sessionId: string;
  provider: HubDataProvider;
  operationStore: OperationStore;
  canGet: boolean;
  canSet: boolean;
  canAttempt: (operation: HubOperation) => boolean;
  onAttempt: (operation: HubOperation) => string | undefined;
  t: (key: CopyKey) => string;
  language: "zh" | "en";
}) {
  const [panelState, setPanelState] = useState(emptyPluginSettingsPanelState);
  const panelView = resolvePluginSettingsPanelView(
    panelState,
    plugin.settingsContributions,
  );
  const { items, contribution, contributionPresent, descriptorsUnknown } =
    panelView;
  const requestSelection = (nextId: string | null) =>
    setPanelState((current) =>
      requestPluginSettingsSelection(
        current,
        nextId,
        plugin.settingsContributions,
      ),
    );
  return (
    <section className="plugin-settings" aria-label={t("pluginSettingsTitle")}>
      <h3>{t("pluginSettingsTitle")}</h3>
      <p>{t("pluginSettingsOrdinaryOnly")}</p>
      {plugin.settingsError ? (
        <p className="operation-unavailable" role="status">
          {t("pluginSettingsReadError")}: {plugin.settingsError}
        </p>
      ) : null}
      {items.length ? (
        <div className="plugin-settings__list">
          {!canGet ? (
            <small className="operation-unavailable">
              {t("pluginSettingsCapabilityMissing")}
            </small>
          ) : null}
          {items.map((item) => (
            <div className="plugin-settings__item" key={item.id}>
              <span>{item.title}</span>
              <Button
                size="small"
                variant="quiet"
                disabled={!canGet || provider.getPluginSettings === undefined}
                title={
                  canGet ? undefined : t("pluginSettingsCapabilityMissing")
                }
                aria-expanded={panelState.openId === item.id}
                onClick={() =>
                  requestSelection(
                    panelState.openId === item.id ? null : item.id,
                  )
                }
              >
                {panelState.openId === item.id
                  ? t("pluginSettingsClose")
                  : t("pluginSettingsOpen")}
              </Button>
            </div>
          ))}
        </div>
      ) : !contribution ? (
        <p className="operation-unavailable">
          {descriptorsUnknown
            ? t("pluginSettingsDescriptorsUnknown")
            : t("pluginSettingsNoContributions")}
        </p>
      ) : null}
      {contribution ? (
        <div className="plugin-settings__active-editor">
          {!contributionPresent ? (
            <div className="plugin-settings__actions">
              <p className="operation-unavailable" role="status">
                {t("pluginSettingsIdentityStale")}
              </p>
              <Button
                size="small"
                variant="quiet"
                onClick={() => requestSelection(null)}
              >
                {t("pluginSettingsClose")}
              </Button>
            </div>
          ) : null}
          <ContributionSettings
            key={plugin.id + ":" + contribution.id}
            plugin={plugin}
            sessionId={sessionId}
            contributionPresent={contributionPresent}
            contributionId={contribution.id}
            contributionTitle={contribution.title}
            provider={provider}
            operationStore={operationStore}
            canGet={canGet}
            canSet={canSet}
            canAttempt={canAttempt}
            onAttempt={onAttempt}
            t={t}
            language={language}
            onDirtyChange={(dirty) =>
              setPanelState((current) =>
                updatePluginSettingsPanelDirty(current, contribution.id, dirty),
              )
            }
          />
        </div>
      ) : null}
      {panelState.pendingSelection !== undefined ? (
        <div
          className="plugin-settings__discard"
          role="alertdialog"
          aria-modal="false"
        >
          <span>{t("pluginSettingsDiscardQuestion")}</span>
          <Button
            size="small"
            variant="quiet"
            onClick={() =>
              setPanelState((current) =>
                settlePluginSettingsDiscard(
                  current,
                  false,
                  plugin.settingsContributions,
                ),
              )
            }
          >
            {t("pluginSettingsKeepEditing")}
          </Button>
          <Button
            size="small"
            variant="danger"
            onClick={() =>
              setPanelState((current) =>
                settlePluginSettingsDiscard(
                  current,
                  true,
                  plugin.settingsContributions,
                ),
              )
            }
          >
            {t("pluginSettingsDiscardChanges")}
          </Button>
        </div>
      ) : null}
    </section>
  );
}

function ContributionSettings({
  plugin,
  sessionId,
  contributionPresent,
  contributionId,
  contributionTitle,
  provider,
  operationStore,
  canGet,
  canSet,
  canAttempt,
  onAttempt,
  t,
  language,
  onDirtyChange,
}: {
  plugin: HubPlugin;
  sessionId: string;
  contributionPresent: boolean;
  contributionId: string;
  contributionTitle: string;
  provider: HubDataProvider;
  operationStore: OperationStore;
  canGet: boolean;
  canSet: boolean;
  canAttempt: (operation: HubOperation) => boolean;
  onAttempt: (operation: HubOperation) => string | undefined;
  t: (key: CopyKey) => string;
  language: "zh" | "en";
  onDirtyChange: (dirty: boolean) => void;
}) {
  const [settings, setSettings] = useState<HubPluginSettings | null>(null);
  const [loadError, setLoadError] = useState("");
  const [loading, setLoading] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [settingsGeneration, setSettingsGeneration] = useState(0);
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [operationId, setOperationId] = useState<string | undefined>(undefined);
  const guardRef = useRef<PluginSettingsEditorGuard | null>(null);
  if (!guardRef.current) guardRef.current = new PluginSettingsEditorGuard();
  const guard = guardRef.current;
  guard.updateIdentity({
    provider,
    sessionId,
    pluginId: plugin.id,
    pluginVersion: plugin.version,
    contributionId,
    contributionPresent,
  });
  const saveTokensRef = useRef(
    new Map<string, ReturnType<typeof guard.beginSave>>(),
  );
  const verifiedOperationRef = useRef<string | undefined>(undefined);
  const identityCurrent = guard.isIdentityCurrent();
  const activity =
    operationId && identityCurrent
      ? operationStore.byId[operationId]
      : undefined;
  const currentSettings = identityCurrent ? settings : null;
  const candidate: HubOperation | undefined = currentSettings
    ? pluginSettingsSetOperation(
        plugin.id,
        contributionId,
        currentSettings,
        currentSettings.value,
      )
    : undefined;
  const pending = Boolean(
    candidate && findPendingOperationForTarget(operationStore, candidate),
  );
  const writeAvailable = Boolean(candidate && canSet && canAttempt(candidate));
  const mustReload = pluginSettingsNeedsExplicitRead(activity);
  const conflictNeedsReload =
    activity?.status === "failed" &&
    (activity.error?.code === "conflict" ||
      activity.error?.code === "invalid_input");

  useEffect(() => {
    guard.activate();
    return () => guard.invalidate();
  }, [guard]);

  useEffect(() => {
    setLoading(false);
    setConfirmDiscard(false);
    setLoadError("");
  }, [
    provider,
    sessionId,
    plugin.id,
    plugin.version,
    contributionId,
    contributionPresent,
  ]);

  const get = async (
    discardEdits: boolean,
    verifyToken?: NonNullable<ReturnType<typeof guard.beginSave>>,
  ) => {
    if (!canGet || !provider.getPluginSettings) {
      setLoadError(t("pluginSettingsCapabilityMissing"));
      return;
    }
    if (dirty && !discardEdits && !verifyToken) {
      setConfirmDiscard(true);
      return;
    }
    if (verifyToken && !guard.canAutoVerify(verifyToken)) return;
    if (discardEdits) {
      guard.markClean();
      setDirty(false);
      onDirtyChange(false);
    }
    const request = guard.beginRead();
    if (!request) return;
    setLoading(true);
    setLoadError("");
    setConfirmDiscard(false);
    try {
      const outcome = await readPluginSettingsForEditor(guard, request, () =>
        provider.getPluginSettings!({
          pluginId: plugin.id,
          contributionId,
        }),
      );
      if (outcome.status === "stale") return;
      if (outcome.status === "failed") {
        setLoadError(
          outcome.error instanceof Error
            ? outcome.error.message
            : String(outcome.error),
        );
        return;
      }
      const result = outcome.value;
      setSettings(result);
      setSettingsGeneration((generation) => generation + 1);
      setDirty(false);
      onDirtyChange(false);
      setOperationId(undefined);
    } finally {
      if (guard.matchesCurrent(request)) setLoading(false);
    }
  };

  useEffect(() => {
    if (
      !activity ||
      activity.status !== "completed" ||
      verifiedOperationRef.current === activity.operationId
    )
      return;
    const saveToken = saveTokensRef.current.get(activity.operationId);
    if (!saveToken || !guard.canAutoVerify(saveToken)) return;
    verifiedOperationRef.current = activity.operationId;
    void get(false, saveToken);
  }, [activity?.operationId, activity?.status, guard]);

  const submit = (value: Record<string, unknown>) => {
    if (
      !currentSettings ||
      !writeAvailable ||
      pending ||
      mustReload ||
      !currentSettings.valid ||
      !currentSettings.schemaMatches
    )
      return;
    const saveToken = guard.beginSave();
    if (!saveToken) return;
    const nextOperation = pluginSettingsSetOperation(
      plugin.id,
      contributionId,
      currentSettings,
      value,
    );
    const id = onAttempt(nextOperation);
    if (id) {
      saveTokensRef.current.set(id, saveToken);
      setOperationId(id);
      guard.markClean();
      setDirty(false);
      onDirtyChange(false);
      setConfirmDiscard(false);
    }
  };

  const markDirty = () => {
    guard.markEdited();
    setDirty(true);
    onDirtyChange(true);
  };

  return (
    <div className="plugin-settings__editor" aria-label={contributionTitle}>
      <div className="plugin-settings__actions">
        <Button
          size="small"
          variant="secondary"
          disabled={!canGet || loading}
          onClick={() => void get(false)}
        >
          {loading ? t("pluginSettingsLoading") : t("pluginSettingsReload")}
        </Button>
        {confirmDiscard ? (
          <>
            <span role="alert">{t("pluginSettingsDiscardQuestion")}</span>
            <Button
              size="small"
              variant="quiet"
              onClick={() => setConfirmDiscard(false)}
            >
              {t("pluginSettingsKeepEditing")}
            </Button>
            <Button
              size="small"
              variant="danger"
              disabled={loading}
              onClick={() => void get(true)}
            >
              {t("pluginSettingsDiscardReload")}
            </Button>
          </>
        ) : null}
      </div>
      {loadError ? (
        <Notice tone="danger">
          {t("pluginSettingsReadError")}: {loadError}
        </Notice>
      ) : null}
      {settings && !identityCurrent && contributionPresent ? (
        <Notice tone="warning">{t("pluginSettingsIdentityStale")}</Notice>
      ) : null}
      {activity?.status === "unknown" ? (
        <Notice tone="warning">{t("pluginSettingsUnknownQuery")}</Notice>
      ) : null}
      {conflictNeedsReload ? (
        <Notice tone="warning">{t("pluginSettingsConflictReload")}</Notice>
      ) : null}
      {mustReload && activity?.status === "failed" && !conflictNeedsReload ? (
        <Notice tone="warning">{t("pluginSettingsUnknownQuery")}</Notice>
      ) : null}
      {activity?.status === "failed" ? (
        <Notice tone="danger">
          {activity.error?.message ?? t("pluginSettingsSaveFailed")}
        </Notice>
      ) : null}
      {identityCurrent &&
      activity?.status === "completed" &&
      isPluginSettingsUpdated(activity.output, plugin.id, contributionId) ? (
        <Notice tone={activity.output.restartRequired ? "warning" : "info"}>
          {t("pluginSettingsSaved")}{" "}
          {activity.output.restartRequired
            ? t("pluginSettingsRestartRequired")
            : t("pluginSettingsSavedStopped")}
        </Notice>
      ) : null}
      {settings ? (
        <>
          <dl className="plugin-settings__meta">
            <div>
              <dt>{t("pluginSettingsRevision")}</dt>
              <dd>{settings.revision}</dd>
            </div>
            <div>
              <dt>{t("pluginSettingsApplyState")}</dt>
              <dd>{t(pluginSettingsApplyCopyKey(settings.applyState))}</dd>
            </div>
            {settings.savedVersion ? (
              <div>
                <dt>{t("pluginSettingsSavedVersion")}</dt>
                <dd>{settings.savedVersion}</dd>
              </div>
            ) : null}
          </dl>
          {!settings.schemaMatches || !settings.valid ? (
            <Notice tone="warning">{t("pluginSettingsSchemaMismatch")}</Notice>
          ) : null}
          {settings.schemaMatches && settings.valid && canSet ? (
            <SchemaForm
              key={
                settingsGeneration +
                ":" +
                settings.revision +
                ":" +
                settings.ownerVersion
              }
              schema={settings.schema}
              initialValue={settings.value}
              valueMode="configuration"
              unsetLabel={t("schemaValueUnset")}
              trueLabel={t("schemaValueTrue")}
              falseLabel={t("schemaValueFalse")}
              disabled={
                !identityCurrent ||
                loading ||
                !writeAvailable ||
                pending ||
                mustReload
              }
              submitLabel={
                pending ||
                activity?.status === "accepted" ||
                activity?.status === "running"
                  ? t("pluginSettingsSaving")
                  : t("pluginSettingsSave")
              }
              formatIssue={(issue) => schemaValidationMessage(language, issue)}
              onDirty={markDirty}
              onSubmit={submit}
            />
          ) : (
            <p className="operation-unavailable">
              {canSet
                ? mustReload
                  ? t("pluginSettingsConflictReload")
                  : t("capabilityUnavailable")
                : t("pluginSettingsWriteCapabilityMissing")}
            </p>
          )}
          {(pending ||
            activity?.status === "accepted" ||
            activity?.status === "running") && (
            <p role="status">{t("pluginSettingsSaving")}</p>
          )}
          {canSet &&
          !writeAvailable &&
          !pending &&
          !mustReload &&
          settings.schemaMatches &&
          settings.valid ? (
            <p className="operation-unavailable">
              {t("pluginSettingsWriteUnavailable")}
            </p>
          ) : null}
          {activity?.status === "unknown" && (
            <Button
              size="small"
              variant="secondary"
              disabled={!canGet || loading}
              onClick={() => void get(false)}
            >
              {t("pluginSettingsConfirmByReading")}
            </Button>
          )}
        </>
      ) : (
        <p className="operation-unavailable">{t("pluginSettingsLoadPrompt")}</p>
      )}
    </div>
  );
}

function pluginSettingsApplyCopyKey(
  state: HubPluginSettings["applyState"],
): CopyKey {
  if (state === "running-current") return "pluginSettingsApplyCurrent";
  if (state === "restart-required") return "pluginSettingsApplyRestart";
  return "pluginSettingsApplyStopped";
}
