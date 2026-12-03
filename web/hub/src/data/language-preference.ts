export type UiLanguage = "zh" | "en";
import type { HubSnapshot, HubUiEvent } from "./model.js";
import type { EventApplyResult } from "./operation-state.js";
export type LanguagePreferenceMode = "local" | "native";
export type LanguageSaveStatus =
  "idle" | "saving" | "saved" | "failed" | "unknown";

export interface NativeLanguageError {
  code: "storage_error";
  message: string;
}

export interface LanguagePreferenceState {
  mode: LanguagePreferenceMode;
  selected: UiLanguage;
  persisted: UiLanguage | null | undefined;
  storageError: NativeLanguageError | null | undefined;
  dirty: boolean;
  pending: boolean;
  status: LanguageSaveStatus;
  errorCode?: string;
}

export interface LanguageSaveToken {
  id: number;
  sessionId: string;
  language: UiLanguage;
  draftRevision: number;
  sequenceAtStart: number;
}

export class LanguagePreferenceController {
  private current?: LanguageSaveToken;
  private unresolved?: LanguageSaveToken;
  private nextId = 0;
  private draftRevision = 0;
  private sessionId?: string;
  private sequence = 0;
  private authority?: UiLanguage | null;
  private receiptOverlay?: {
    sessionId: string;
    language: UiLanguage;
    sequence: number;
    eventSeen: boolean;
  };
  private currentState: LanguagePreferenceState;

  constructor(mode: LanguagePreferenceMode, initial: UiLanguage) {
    this.currentState = {
      mode,
      selected: initial,
      persisted: mode === "local" ? initial : undefined,
      storageError: undefined,
      dirty: false,
      pending: false,
      status: "idle",
    };
  }

  get state(): LanguagePreferenceState {
    return { ...this.currentState };
  }

  setMode(mode: LanguagePreferenceMode): LanguagePreferenceState {
    this.currentState = { ...this.currentState, mode };
    return this.state;
  }

  select(language: UiLanguage): LanguagePreferenceState {
    this.draftRevision += 1;
    const known = this.currentState.persisted;
    const dirty =
      this.currentState.mode === "local"
        ? language !== this.currentState.selected
        : known === null ||
          known === undefined ||
          this.currentState.storageError != null ||
          language !== known;
    this.currentState = {
      ...this.currentState,
      selected: language,
      dirty,
      status:
        this.currentState.status === "saving" ||
        this.currentState.status === "unknown"
          ? this.currentState.status
          : "idle",
      errorCode: undefined,
    };
    return this.state;
  }

  applySnapshot(input: {
    sessionId: string;
    sequence: number;
    language?: UiLanguage | null;
    languageError?: NativeLanguageError | null;
    explicitConfirmation?: boolean;
  }): LanguagePreferenceState {
    this.resetForSession(input.sessionId);
    if (input.sequence < this.sequence) return this.state;
    const language = input.language;
    const error = input.languageError;

    if (
      this.receiptOverlay?.sessionId === input.sessionId &&
      this.receiptOverlay.language !== language &&
      !(
        this.receiptOverlay.eventSeen &&
        input.sequence > this.receiptOverlay.sequence
      )
    ) {
      this.sequence = Math.max(this.sequence, input.sequence);
      return this.state;
    }

    this.sequence = input.sequence;
    if (language === "zh" || language === "en" || language === null) {
      this.authority = language;
      this.currentState = {
        ...this.currentState,
        persisted: language,
        storageError: error ?? null,
      };
    } else {
      this.currentState = {
        ...this.currentState,
        persisted: undefined,
        storageError: undefined,
      };
    }

    if (input.explicitConfirmation && this.currentState.status === "unknown") {
      const token = this.unresolved;
      if (
        token &&
        (language === "zh" || language === "en") &&
        !error &&
        language === token.language
      ) {
        this.unresolved = undefined;
        this.receiptOverlay = undefined;
        this.finishConfirmed(token, language);
      } else if (token && (language === "zh" || language === "en") && !error) {
        this.unresolved = undefined;
        this.receiptOverlay = undefined;
        this.currentState = {
          ...this.currentState,
          status: "idle",
          errorCode: undefined,
          dirty: this.currentState.selected !== language,
        };
      } else if (token && error) {
        this.currentState = {
          ...this.currentState,
          status: "unknown",
          errorCode: error.code,
        };
      }
    }

    if (!this.currentState.pending && this.currentState.status !== "unknown") {
      if (!this.currentState.dirty) {
        this.currentState = {
          ...this.currentState,
          selected: language === "zh" || language === "en" ? language : "zh",
        };
      } else if (language === this.currentState.selected && !error) {
        this.currentState = { ...this.currentState, dirty: false };
      }
    }
    if (
      this.receiptOverlay?.sessionId === input.sessionId &&
      language === this.receiptOverlay.language
    )
      this.receiptOverlay = undefined;
    return this.state;
  }

  applyLanguageEvent(input: {
    sessionId: string;
    sequence: number;
    language: UiLanguage;
  }): LanguagePreferenceState {
    // 语言事件不能声明自己属于新的权威会话；会话只由snapshot切换。
    if (this.sessionId !== input.sessionId) return this.state;
    if (input.sequence <= this.sequence) return this.state;
    this.sessionId = input.sessionId;
    this.sequence = input.sequence;
    this.authority = input.language;
    this.receiptOverlay = {
      sessionId: input.sessionId,
      language: input.language,
      sequence: input.sequence,
      eventSeen: true,
    };
    this.currentState = {
      ...this.currentState,
      persisted: input.language,
      storageError: null,
    };

    const token = this.current ?? this.unresolved;
    if (token && token.sessionId === input.sessionId) {
      if (token.language === input.language) {
        this.current = undefined;
        this.unresolved = undefined;
        this.finishConfirmed(token, input.language);
      } else if (input.sequence > token.sequenceAtStart) {
        this.current = undefined;
        this.unresolved = token;
        this.currentState = {
          ...this.currentState,
          pending: false,
          status: "unknown",
          errorCode: "unconfirmed",
        };
      }
      return this.state;
    }

    if (this.currentState.dirty) {
      this.currentState = {
        ...this.currentState,
        dirty: this.currentState.selected !== input.language,
      };
    } else {
      this.currentState = {
        ...this.currentState,
        selected: input.language,
        status: "saved",
        errorCode: undefined,
      };
    }
    return this.state;
  }

  beginSave(
    sessionId: string,
    sequence: number,
  ): LanguageSaveToken | undefined {
    if (
      this.currentState.mode !== "native" ||
      !this.currentState.dirty ||
      this.currentState.pending ||
      this.currentState.status === "unknown"
    )
      return undefined;
    const token: LanguageSaveToken = {
      id: ++this.nextId,
      sessionId,
      language: this.currentState.selected,
      draftRevision: this.draftRevision,
      sequenceAtStart: Math.max(sequence, this.sequence),
    };
    this.current = token;
    this.currentState = {
      ...this.currentState,
      pending: true,
      status: "saving",
      errorCode: undefined,
    };
    return token;
  }

  acceptReceipt(
    token: LanguageSaveToken,
    language: UiLanguage,
    sessionId: string,
  ): LanguagePreferenceState {
    if (this.current?.id !== token.id || sessionId !== token.sessionId)
      return this.state;
    if (
      this.authority !== undefined &&
      this.sequence > token.sequenceAtStart &&
      this.authority !== language
    ) {
      this.current = undefined;
      this.unresolved = token;
      this.currentState = {
        ...this.currentState,
        pending: false,
        status: "unknown",
        errorCode: "unconfirmed",
      };
      return this.state;
    }
    this.current = undefined;
    this.receiptOverlay = {
      sessionId,
      language,
      sequence: this.sequence,
      eventSeen: false,
    };
    this.authority = language;
    this.currentState = {
      ...this.currentState,
      persisted: language,
      storageError: null,
      pending: false,
      status: "saved",
      errorCode: undefined,
    };
    this.finishConfirmed(token, language);
    return this.state;
  }

  fail(
    token: LanguageSaveToken,
    errorCode: string,
    unknown: boolean,
  ): LanguagePreferenceState {
    if (this.current?.id !== token.id) return this.state;
    this.current = undefined;
    if (unknown) this.unresolved = token;
    this.currentState = {
      ...this.currentState,
      pending: false,
      status: unknown ? "unknown" : "failed",
      errorCode,
    };
    return this.state;
  }

  markLocalSaved(language: UiLanguage): LanguagePreferenceState {
    this.currentState = {
      ...this.currentState,
      selected: language,
      persisted: language,
      dirty: false,
      pending: false,
      status: "saved",
      errorCode: undefined,
    };
    return this.state;
  }

  private finishConfirmed(
    token: LanguageSaveToken,
    language: UiLanguage,
  ): void {
    const draftUnchanged = this.draftRevision === token.draftRevision;
    this.currentState = {
      ...this.currentState,
      selected: draftUnchanged ? language : this.currentState.selected,
      dirty: draftUnchanged ? false : this.currentState.selected !== language,
      pending: false,
      status: draftUnchanged ? "saved" : "idle",
      errorCode: undefined,
    };
  }

  private resetForSession(sessionId: string): void {
    if (this.sessionId === undefined) {
      this.sessionId = sessionId;
      return;
    }
    if (this.sessionId === sessionId) return;
    this.sessionId = sessionId;
    this.sequence = 0;
    this.authority = undefined;
    this.receiptOverlay = undefined;
    if (this.current && this.current.sessionId !== sessionId) {
      this.unresolved = this.current;
      this.current = undefined;
      this.currentState = {
        ...this.currentState,
        pending: false,
        status: "unknown",
        errorCode: "offline",
      };
    }
  }
}

/** App先通过统一事件session/seq fence，再让语言控制器消费事件。 */
export function applyCurrentLanguageEvent(
  controller: LanguagePreferenceController,
  event: Extract<HubUiEvent, { type: "settings.language-changed" }>,
  applied: EventApplyResult,
  snapshot: HubSnapshot,
): LanguagePreferenceState | null {
  if (
    applied.duplicate ||
    applied.newSession ||
    event.sessionId !== snapshot.sessionId ||
    event.sequence <= snapshot.sequence
  )
    return null;
  return controller.applyLanguageEvent(event);
}

export function isUnknownLanguageSaveFailure(error: {
  kind?: string;
  code?: string;
}): boolean {
  return (
    error.kind === "unknown" ||
    error.kind === "offline" ||
    ["timeout", "offline", "invalid_response", "unknown"].includes(
      error.code ?? "",
    )
  );
}

export async function runLanguageSaveRequest(input: {
  controller: LanguagePreferenceController;
  sessionId: string;
  sequence: number;
  getSessionId: () => string;
  execute: (language: UiLanguage) => Promise<unknown>;
  onState?: (state: LanguagePreferenceState) => void;
}): Promise<{
  kind: "blocked" | "saved" | "failed" | "unknown";
  state: LanguagePreferenceState;
  errorCode?: string;
  errorKind?: string;
  errorMessage?: string;
}> {
  const token = input.controller.beginSave(input.sessionId, input.sequence);
  if (!token) return { kind: "blocked", state: input.controller.state };
  input.onState?.(input.controller.state);
  try {
    const receipt = await input.execute(token.language);
    if (
      !receipt ||
      typeof receipt !== "object" ||
      (receipt as Record<string, unknown>).kind !== "language-updated" ||
      (receipt as Record<string, unknown>).language !== token.language ||
      (receipt as Record<string, unknown>).restartRequired !== false
    ) {
      const invalid = new Error(
        "Desktop service returned an invalid language receipt.",
      );
      Object.assign(invalid, { code: "invalid_response", kind: "unknown" });
      throw invalid;
    }
    const currentSession = input.getSessionId();
    if (currentSession !== token.sessionId) {
      const state = input.controller.fail(token, "offline", true);
      input.onState?.(state);
      return { kind: "unknown", state, errorCode: "offline" };
    }
    const state = input.controller.acceptReceipt(
      token,
      token.language,
      currentSession,
    );
    input.onState?.(state);
    return state.status === "unknown" || state.persisted !== token.language
      ? { kind: "unknown", state, errorCode: "unconfirmed" }
      : { kind: "saved", state };
  } catch (error) {
    const detail =
      error && typeof error === "object"
        ? (error as { kind?: string; code?: string; message?: string })
        : undefined;
    const errorCode = detail?.code ?? detail?.kind ?? "unknown";
    const unknown = isUnknownLanguageSaveFailure(detail ?? {});
    const state = input.controller.fail(token, errorCode, unknown);
    input.onState?.(state);
    return {
      kind: unknown ? "unknown" : "failed",
      state,
      errorCode,
      errorKind: detail?.kind,
      errorMessage: detail?.message ?? String(error),
    };
  }
}
