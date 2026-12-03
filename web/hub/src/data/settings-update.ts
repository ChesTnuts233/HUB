import type { HubExecuteReceipt } from "./model.js";
import { HubDataError } from "./model.js";

type SettingsUpdatedReceipt = Extract<
  HubExecuteReceipt,
  { kind: "settings-updated" }
>;

export async function runSettingsUpdateRequest({
  execute,
  setPending,
  onReceipt,
  onError,
  onSettled,
}: {
  execute: () => Promise<HubExecuteReceipt>;
  setPending: (pending: boolean) => void;
  onReceipt: (receipt: SettingsUpdatedReceipt) => Promise<void> | void;
  onError: (error: unknown) => void;
  onSettled: () => void;
}): Promise<void> {
  setPending(true);
  try {
    const receipt = await execute();
    if (receipt.kind !== "settings-updated") {
      throw new HubDataError(
        "unknown",
        "Desktop service returned an unexpected settings receipt.",
        "invalid_response",
        "settings.update",
      );
    }
    await onReceipt(receipt);
  } catch (error) {
    onError(error);
  } finally {
    onSettled();
    setPending(false);
  }
}
