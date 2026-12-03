import { createElement } from "react";
import { Badge, Button, Card } from "@hub/ui";
import { translate, type Language } from "./i18n.js";
import type { HubSettings, HubUiContributionDescriptor } from "./data/model.js";

export function UiContributionList({
  owner,
  placement = "panel",
  toolId,
  toolVersion,
  descriptors,
  customUi,
  language,
}: {
  owner?: { kind: "tool" | "plugin"; id: string };
  placement?: "panel" | "main-menu" | "tool-context";
  toolId?: string;
  toolVersion?: string;
  descriptors?: readonly HubUiContributionDescriptor[];
  customUi?: HubSettings["customUi"];
  language: Language;
}) {
  const entries = descriptors?.filter((entry) => {
    if (entry.placement !== placement) return false;
    if (placement === "main-menu") return true;
    if (placement === "tool-context")
      return (
        toolId !== undefined &&
        toolVersion !== undefined &&
        toolVersion.length > 0 &&
        entry.eligibleToolIds.includes(toolId)
      );
    return Boolean(
      owner && entry.owner.kind === owner.kind && entry.owner.id === owner.id,
    );
  });
  if (!entries?.length) return null;
  const heading =
    placement === "main-menu"
      ? "customUiMainMenu"
      : placement === "tool-context"
        ? "customUiToolActions"
        : "customUiPanels";

  return createElement(
    "section",
    {
      className: "detail-section",
      "aria-label": translate(language, heading),
    },
    createElement(
      "div",
      { className: "section-title-row" },
      createElement("h2", null, translate(language, heading)),
      createElement(Badge, {
        tone: "warning",
        children: translate(language, "customUiDisabled"),
      }),
    ),
    createElement(
      "div",
      { className: "custom-ui-contribution-list" },
      ...entries.map((entry) =>
        createElement(
          Card,
          {
            className: "custom-ui-contribution",
            key:
              entry.owner.kind +
              ":" +
              entry.owner.id +
              ":" +
              entry.contributionId,
          },
          createElement(
            "div",
            null,
            createElement("h3", null, entry.title),
            placement === "tool-context" && toolId && toolVersion
              ? createElement(
                  "small",
                  null,
                  translate(language, "customUiEligibleTool")
                    .replace("{toolId}", toolId)
                    .replace("{version}", toolVersion),
                )
              : null,
            createElement(
              "p",
              null,
              entry.disabledReason === "isolation-pending"
                ? translate(language, "customUiIsolationPending")
                : translate(language, "customUiUnavailable"),
            ),
            createElement(Button, {
              size: "small",
              variant: "secondary",
              disabled: !customUi?.enabled || !entry.mountable,
              children: translate(
                language,
                placement === "main-menu"
                  ? "customUiOpenMenu"
                  : placement === "tool-context"
                    ? "customUiOpenAction"
                    : "customUiOpen",
              ),
            }),
          ),
        ),
      ),
    ),
  );
}
