import { DownloadIcon } from "../../components/icons.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import { cx } from "../../lib/cx.ts"
import { compressedRatioPercent, formatBytes, formatSavings, formatSizePair, savingsPercent } from "../../lib/format.ts"
import { outputNameFor, targetLabel, type CompressionItem } from "./compressorRules.ts"

const pillClass =
  "inline-flex items-center whitespace-nowrap rounded-pill px-2.5 py-0.5 font-mono text-label-sm font-bold tabular-nums"

const StatusPill = ({ item }: { item: CompressionItem }) => {
  const { t } = useI18n()
  switch (item.stage) {
    case "completed":
      if (item.noGain) {
        return <span className={cx(pillClass, "bg-surface-subtle font-semibold text-ink-muted")}>{t("row.noGain")}</span>
      }
      return (
        <span className={cx(pillClass, "border-thin border-success-border bg-success-soft text-success")}>
          {item.compressedSize === null ? t("row.done") : formatSavings(savingsPercent(item.originalSize, item.compressedSize))}
        </span>
      )
    case "failed":
      return <span className={cx(pillClass, "border-thin border-danger-border bg-danger-soft text-danger")}>{t("row.failed")}</span>
    case "uploading":
      return <span className={cx(pillClass, "font-medium text-brand")}>{t("row.uploading", { percent: Math.round(item.uploadRatio * 100) })}</span>
    case "queued":
      return (
        <span className={cx(pillClass, "font-medium text-warning")}>
          {item.queuePosition !== null && item.queuePosition > 0
            ? t("row.queuedAt", { position: item.queuePosition })
            : t("row.queued")}
        </span>
      )
    case "processing":
      return <span className={cx(pillClass, "font-medium text-warning")}>{t("row.processing")}</span>
    case "waiting":
      return <span className={cx(pillClass, "font-medium text-ink-muted")}>{t("row.waiting")}</span>
  }
}

const Sizes = ({ item }: { item: CompressionItem }) => {
  const { t } = useI18n()
  if (item.stage === "failed") {
    return (
      <span className="truncate text-danger" title={item.error ?? undefined}>
        {item.error ?? t("row.compressFailed")}
      </span>
    )
  }
  if (item.stage === "completed" && item.compressedSize !== null) {
    const pair = formatSizePair(item.originalSize, item.compressedSize)
    return (
      <span className="truncate">
        {pair.original} <span className="text-ink-muted">→</span> <span className="font-semibold text-ink">{pair.compressed}</span>
      </span>
    )
  }
  return <span className="truncate">{formatBytes(item.originalSize)}</span>
}

const barFill = (item: CompressionItem): { className: string; width: number } => {
  switch (item.stage) {
    case "completed":
      if (item.noGain) return { className: "bg-ink-muted", width: 100 }
      return { className: "bg-success-fill", width: item.compressedSize === null ? 100 : compressedRatioPercent(item.originalSize, item.compressedSize) }
    case "uploading":
      return { className: "bg-brand", width: Math.round(item.uploadRatio * 100) }
    case "queued":
    case "processing":
      return { className: "animate-pulse bg-warning-fill", width: 100 }
    case "failed":
      return { className: "bg-danger", width: 100 }
    case "waiting":
      return { className: "bg-border", width: 0 }
  }
}

export const ResultRow = ({ item }: { item: CompressionItem }) => {
  const { t } = useI18n()
  const fill = barFill(item)
  const name = outputNameFor(item)
  const downloadable = item.stage === "completed" && item.compressedUrl !== null
  return (
    <li className="grid grid-result-card items-center gap-2.5 rounded-md border-thin border-border bg-surface p-3.5 shadow-xs md:grid-result-row md:gap-4 md:rounded-none md:border-x-0 md:border-t-0 md:border-border-subtle md:px-6 md:py-3.5 md:shadow-none md:last:border-b-0">
      <div
        className="area-thumb hidden size-10 items-center justify-center rounded-sm border-thin border-brand-border bg-brand-soft md:flex"
        aria-hidden="true"
      >
        <span className="font-mono text-micro font-bold text-brand">{item.format}</span>
      </div>
      <p className="area-name flex min-w-0 items-center gap-2 font-mono text-label font-semibold text-ink md:text-ui" title={item.name}>
        <span className="min-w-0 truncate">{item.name}</span>
        {item.target && (
          <span className="shrink-0 rounded-xs bg-brand-soft px-1.5 py-0.5 text-micro font-bold text-brand">
            → {targetLabel(item.target)}
          </span>
        )}
      </p>
      <p className="area-sizes flex min-w-0 font-mono text-label text-ink-muted tabular-nums md:text-ui">
        <Sizes item={item} />
      </p>
      <div className="area-bars flex items-center" aria-hidden="true">
        <div className="h-1.5 w-full overflow-hidden rounded-pill bg-border">
          <div className={cx("h-full rounded-pill transition-all", fill.className)} style={{ width: `${fill.width}%` }} />
        </div>
      </div>
      <div className="area-pill md:justify-self-end">
        <StatusPill item={item} />
      </div>
      {downloadable ? (
        <a
          href={item.compressedUrl ?? undefined}
          download={name}
          aria-label={t("row.downloadAria", { name })}
          className="area-download flex size-11 items-center justify-center justify-self-end rounded-sm border-thin border-border bg-surface text-ink transition-colors hover:border-brand hover:bg-brand-soft hover:text-brand"
        >
          <DownloadIcon className="size-4.5" />
        </a>
      ) : (
        <span className="area-download size-11 justify-self-end" aria-hidden="true" />
      )}
    </li>
  )
}
