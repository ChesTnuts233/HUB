import {
  cloneElement,
  isValidElement,
  type ButtonHTMLAttributes,
  type HTMLAttributes,
  type ReactElement,
  type ReactNode,
} from "react";

export type IconName =
  | "grid"
  | "box"
  | "plus"
  | "activity"
  | "puzzle"
  | "settings"
  | "search"
  | "arrow"
  | "chevron"
  | "check"
  | "clock"
  | "folder"
  | "moon"
  | "sun"
  | "spark"
  | "alert"
  | "refresh"
  | "filter"
  | "copy"
  | "terminal"
  | "minimize"
  | "maximize"
  | "restore"
  | "close";

const iconPaths: Record<IconName, ReactNode> = {
  grid: (
    <>
      <rect x="3.5" y="3.5" width="7" height="7" rx="1.5" />
      <rect x="13.5" y="3.5" width="7" height="7" rx="1.5" />
      <rect x="3.5" y="13.5" width="7" height="7" rx="1.5" />
      <rect x="13.5" y="13.5" width="7" height="7" rx="1.5" />
    </>
  ),
  box: (
    <>
      <path d="m12 3 8.5 4.5v9L12 21l-8.5-4.5v-9L12 3Z" />
      <path d="m3.8 7.7 8.2 4.5 8.2-4.5M12 12.2V21" />
    </>
  ),
  plus: (
    <>
      <path d="M12 5v14M5 12h14" />
    </>
  ),
  activity: (
    <>
      <path d="M3 12h4l3-8 4 16 3-8h4" />
    </>
  ),
  puzzle: (
    <>
      <path d="M8 4a2.5 2.5 0 1 1 5 0v1h3a2 2 0 0 1 2 2v3h1a2.5 2.5 0 1 1 0 5h-1v3a2 2 0 0 1-2 2h-3v-1a2.5 2.5 0 1 0-5 0v1H5a2 2 0 0 1-2-2v-3h1a2.5 2.5 0 1 0 0-5H3V7a2 2 0 0 1 2-2h3V4Z" />
    </>
  ),
  settings: (
    <>
      <path d="M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7Z" />
      <path d="m19.4 15 .1.1a1.8 1.8 0 0 1-2.5 2.5l-.1-.1a1.8 1.8 0 0 0-3.1 1.3v.2a1.8 1.8 0 0 1-3.6 0v-.2a1.8 1.8 0 0 0-3.1-1.3l-.1.1a1.8 1.8 0 1 1-2.5-2.5l.1-.1a1.8 1.8 0 0 0-1.3-3.1h-.2a1.8 1.8 0 0 1 0-3.6h.2a1.8 1.8 0 0 0 1.3-3.1l-.1-.1a1.8 1.8 0 1 1 2.5-2.5l.1.1a1.8 1.8 0 0 0 3.1-1.3v-.2a1.8 1.8 0 0 1 3.6 0v.2a1.8 1.8 0 0 0 3.1 1.3l.1-.1a1.8 1.8 0 0 1 2.5 2.5l-.1.1a1.8 1.8 0 0 0 1.3 3.1h.2a1.8 1.8 0 0 1 0 3.6h-.2a1.8 1.8 0 0 0-1.3 3.1Z" />
    </>
  ),
  search: (
    <>
      <circle cx="10.8" cy="10.8" r="6.8" />
      <path d="m16 16 4.5 4.5" />
    </>
  ),
  arrow: (
    <>
      <path d="M5 12h14M13 6l6 6-6 6" />
    </>
  ),
  chevron: (
    <>
      <path d="m9 18 6-6-6-6" />
    </>
  ),
  check: (
    <>
      <path d="m5 12 4.5 4.5L19 7" />
    </>
  ),
  clock: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3 2" />
    </>
  ),
  folder: (
    <>
      <path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z" />
      <path d="M3 10h18" />
    </>
  ),
  moon: (
    <>
      <path d="M20.5 15.5A8.5 8.5 0 0 1 8.5 3.5 8.5 8.5 0 1 0 20.5 15.5Z" />
    </>
  ),
  sun: (
    <>
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2m0 16v2M4.93 4.93l1.42 1.42m11.3 11.3 1.42 1.42M2 12h2m16 0h2M4.93 19.07l1.42-1.42m11.3-11.3 1.42-1.42" />
    </>
  ),
  spark: (
    <>
      <path d="m12 3 1.5 6.5L20 11l-6.5 1.5L12 19l-1.5-6.5L4 11l6.5-1.5L12 3Z" />
      <path d="m19 15 .7 2.3L22 18l-2.3.7L19 21l-.7-2.3L16 18l2.3-.7L19 15Z" />
    </>
  ),
  alert: (
    <>
      <path d="M10.3 4.3 2.8 17.2A1.8 1.8 0 0 0 4.4 20h15.2a1.8 1.8 0 0 0 1.6-2.8L13.7 4.3a2 2 0 0 0-3.4 0Z" />
      <path d="M12 9v4m0 3h.01" />
    </>
  ),
  refresh: (
    <>
      <path d="M20 7v5h-5M4 17v-5h5" />
      <path d="M5.6 9A7 7 0 0 1 18 6l2 2M4 16l2 2a7 7 0 0 0 12.4-3" />
    </>
  ),
  filter: (
    <>
      <path d="M4 6h16M7 12h10m-7 6h4" />
    </>
  ),
  copy: (
    <>
      <rect x="9" y="9" width="11" height="11" rx="2" />
      <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
    </>
  ),
  terminal: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="m7 9 3 3-3 3m5 0h5" />
    </>
  ),
  minimize: (
    <>
      <path d="M5 12h14" />
    </>
  ),
  maximize: (
    <>
      <rect x="5" y="5" width="14" height="14" rx="1.5" />
    </>
  ),
  restore: (
    <>
      <rect x="5" y="8" width="11" height="11" rx="1.5" />
      <path d="M9 8V6.5A1.5 1.5 0 0 1 10.5 5h7A1.5 1.5 0 0 1 19 6.5v7a1.5 1.5 0 0 1-1.5 1.5H16" />
    </>
  ),
  close: (
    <>
      <path d="M6 6l12 12M18 6 6 18" />
    </>
  ),
};

export function Icon({
  name,
  size = 18,
  className,
}: {
  name: IconName;
  size?: number;
  className?: string;
}) {
  return (
    <svg
      aria-hidden="true"
      className={className}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {iconPaths[name]}
    </svg>
  );
}

type ButtonVariant = "primary" | "secondary" | "quiet" | "danger";
export function Button({
  variant = "secondary",
  size = "medium",
  leadingIcon,
  children,
  className = "",
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  size?: "small" | "medium";
  leadingIcon?: IconName;
}) {
  return (
    <button
      className={`ui-button ui-button--${variant} ui-button--${size} ${className}`}
      {...props}
    >
      {leadingIcon ? <Icon name={leadingIcon} size={16} /> : null}
      <span>{children}</span>
    </button>
  );
}

export function Card({
  className = "",
  ...props
}: HTMLAttributes<HTMLElement>) {
  return <section className={`ui-card ${className}`} {...props} />;
}

export function Badge({
  tone = "neutral",
  children,
}: {
  tone?: "neutral" | "success" | "warning" | "danger" | "info";
  children: ReactNode;
}) {
  return <span className={`ui-badge ui-badge--${tone}`}>{children}</span>;
}

export function Notice({
  tone = "info",
  title,
  children,
  className = "",
}: {
  tone?: "info" | "warning" | "danger";
  title?: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={`ui-notice ui-notice--${tone} ${className}`}
      role={tone === "danger" ? "alert" : "status"}
      aria-live={tone === "danger" ? "assertive" : "polite"}
    >
      <Icon
        name={
          tone === "danger" ? "alert" : tone === "warning" ? "clock" : "spark"
        }
        size={18}
      />
      <div className="ui-notice__content">
        {title ? <strong>{title}</strong> : null}
        <div>{children}</div>
      </div>
    </div>
  );
}

export function EmptyState({
  icon = "box",
  title,
  children,
  action,
}: {
  icon?: IconName;
  title: string;
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="ui-empty">
      <span className="ui-empty__icon">
        <Icon name={icon} size={24} />
      </span>
      <h3>{title}</h3>
      <p>{children}</p>
      {action ? <div className="ui-empty__action">{action}</div> : null}
    </div>
  );
}

export function SectionHeading({
  eyebrow,
  title,
  description,
  action,
}: {
  eyebrow?: string;
  title: string;
  description?: string;
  action?: ReactNode;
}) {
  return (
    <div className="ui-section-heading">
      <div>
        {eyebrow ? <div className="ui-eyebrow">{eyebrow}</div> : null}
        <h1>{title}</h1>
        {description ? <p>{description}</p> : null}
      </div>
      {action ? (
        <div className="ui-section-heading__action">{action}</div>
      ) : null}
    </div>
  );
}

export function Field({
  id,
  label,
  hint,
  error,
  required = false,
  children,
  className = "",
}: {
  id: string;
  label: string;
  hint?: string;
  error?: string;
  required?: boolean;
  children: ReactNode;
  className?: string;
}) {
  const hintId = hint ? `${id}-hint` : undefined;
  const errorId = error ? `${id}-error` : undefined;
  const describedBy = [hintId, errorId].filter(Boolean).join(" ") || undefined;
  const control = isValidElement(children)
    ? cloneElement(children as ReactElement<Record<string, unknown>>, {
        id,
        "aria-describedby": describedBy,
        "aria-invalid": error ? true : undefined,
        "aria-required": required ? true : undefined,
      })
    : children;
  return (
    <div className={`ui-field ${className}`}>
      <label className="ui-field__label" htmlFor={id}>
        {label}
        {required ? <span aria-hidden="true"> *</span> : null}
      </label>
      {control}
      {hint ? (
        <small className="ui-field__hint" id={hintId}>
          {hint}
        </small>
      ) : null}
      {error ? (
        <small className="ui-field__error" id={errorId} role="alert">
          {error}
        </small>
      ) : null}
    </div>
  );
}

export type TableColumn<Row> = {
  key: string;
  header: ReactNode;
  render: (row: Row) => ReactNode;
  align?: "start" | "end";
};

export function DataTable<Row>({
  columns,
  rows,
  rowKey,
  label,
  emptyMessage,
}: {
  columns: TableColumn<Row>[];
  rows: Row[];
  rowKey: (row: Row) => string;
  label: string;
  emptyMessage?: string;
}) {
  if (rows.length === 0) {
    return emptyMessage ? (
      <div className="ui-table-empty" role="status">
        {emptyMessage}
      </div>
    ) : null;
  }
  return (
    <div
      className="ui-table-scroll"
      role="region"
      aria-label={label}
      tabIndex={0}
    >
      <table className="ui-table">
        <thead>
          <tr>
            {columns.map((column) => (
              <th
                key={column.key}
                scope="col"
                className={column.align === "end" ? "is-end" : undefined}
              >
                {column.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={rowKey(row)}>
              {columns.map((column) => (
                <td
                  key={column.key}
                  className={column.align === "end" ? "is-end" : undefined}
                >
                  {column.render(row)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export type LogEntry = {
  id: string;
  level: string;
  message: string;
  timestamp?: string;
};

export function LogViewer({
  entries,
  label,
  emptyMessage,
  truncated = false,
  dropped = 0,
  truncatedMessage,
  droppedMessage,
}: {
  entries: LogEntry[];
  label: string;
  emptyMessage: string;
  truncated?: boolean;
  dropped?: number;
  truncatedMessage: string;
  droppedMessage: (count: number) => string;
}) {
  return (
    <section className="ui-log-viewer" aria-label={label}>
      {truncated || dropped > 0 ? (
        <Notice tone="warning" title={label}>
          {dropped > 0 ? droppedMessage(dropped) : truncatedMessage}
        </Notice>
      ) : null}
      {entries.length === 0 ? (
        <p className="ui-log-viewer__empty" role="status">
          {emptyMessage}
        </p>
      ) : (
        <ol className="ui-log-viewer__entries">
          {entries.map((entry) => (
            <li className="ui-log-viewer__entry" key={entry.id}>
              {entry.timestamp ? (
                <time className="ui-log-viewer__time">{entry.timestamp}</time>
              ) : null}
              <Badge tone={logTone(entry.level)}>{entry.level}</Badge>
              <pre>{entry.message}</pre>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

function logTone(level: string): "neutral" | "warning" | "danger" | "success" {
  const normalized = level.toLowerCase();
  if (normalized === "error" || normalized === "fatal") return "danger";
  if (normalized === "warn" || normalized === "warning") return "warning";
  if (normalized === "success") return "success";
  if (normalized === "info") return "neutral";
  return "neutral";
}
