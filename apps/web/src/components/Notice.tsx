import type { ReactNode } from "react"
import { useI18n } from "../i18n/I18nProvider.tsx"
import { cx } from "../lib/cx.ts"
import { CloseIcon } from "./icons.tsx"

export type NoticeTone = "warning" | "error" | "info" | "success"

const toneClass: Record<NoticeTone, string> = {
  warning: "border-warning-border bg-warning-soft",
  error: "border-danger-border bg-danger-soft",
  info: "border-brand-border bg-brand-soft",
  success: "border-success-border bg-success-soft",
}

export const Notice = ({
  children,
  tone = "info",
  onDismiss,
  className,
}: {
  children: ReactNode
  tone?: NoticeTone
  onDismiss?: () => void
  className?: string
}) => {
  const { t } = useI18n()
  return (
    <div
      role={tone === "error" ? "alert" : "status"}
      className={cx(
        "flex items-start justify-between gap-3 rounded-md border-thin px-4 py-3 text-ui leading-relaxed text-ink",
        toneClass[tone],
        className,
      )}
    >
      <div className="min-w-0 flex-1">{children}</div>
      {onDismiss && (
        <button
          type="button"
          onClick={onDismiss}
          aria-label={t("notice.close")}
          className="-mr-1.5 -mt-1 flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-xs text-ink-secondary transition-colors hover:text-ink"
        >
          <CloseIcon className="size-4" />
        </button>
      )}
    </div>
  )
}
