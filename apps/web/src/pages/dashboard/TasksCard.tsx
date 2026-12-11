import { useEffect, useState } from "react"
import { errorMessage, listTasks, type TaskRecord, type TaskSource, type TaskStatus } from "../../api/client.ts"
import { Eyebrow } from "../../components/Eyebrow.tsx"
import { DownloadIcon } from "../../components/icons.tsx"
import { Notice } from "../../components/Notice.tsx"
import { Table, Td, Th } from "../../components/Table.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import type { MessageKey } from "../../i18n/messages.ts"
import { cx } from "../../lib/cx.ts"
import {
  formatBytes,
  formatSavings,
  formatSizePair,
  formatUnixRelative,
  outputFileName,
  savingsPercent,
} from "../../lib/format.ts"

const sourceLabelKeys: Record<TaskSource, MessageKey> = {
  web: "tasks.source.web",
  api: "tasks.source.api",
  cli: "tasks.source.cli",
}

const statusDot = (task: TaskRecord): string => {
  if (task.status === "completed" && task.no_gain) return "bg-ink-muted"
  return statusDotByStatus[task.status]
}

const statusDotByStatus: Record<TaskStatus, string> = {
  pending: "bg-warning-fill",
  processing: "bg-warning-fill",
  completed: "bg-success-fill",
  failed: "bg-danger",
}

const statusText = (task: TaskRecord, t: (key: MessageKey, params?: Record<string, string | number>) => string): string => {
  switch (task.status) {
    case "completed":
      return task.no_gain ? `${t("tasks.status.done")} · ${t("tasks.noGain")}` : t("tasks.status.done")
    case "failed":
      return task.error_msg ? `${t("tasks.status.failed")} · ${task.error_msg}` : t("tasks.status.failed")
    case "processing":
      return t("tasks.status.processing")
    case "pending":
      return t("tasks.status.pending")
  }
}

const SizeCell = ({ task }: { task: TaskRecord }) => {
  if (task.compressed_size === null) return <>{formatBytes(task.original_size)}</>
  const pair = formatSizePair(task.original_size, task.compressed_size)
  return (
    <>
      {pair.original} → {pair.compressed}
    </>
  )
}

const ActionCell = ({ task }: { task: TaskRecord }) => {
  const { t } = useI18n()
  if (task.downloadable && task.compressed_url) {
    return (
      <a
        href={task.compressed_url}
        download={outputFileName(task.original_name, task.output_format)}
        className="font-semibold text-brand transition-colors hover:text-brand-hover"
      >
        {t("tasks.download")}
      </a>
    )
  }
  if (task.status === "failed") return <span className="text-ink-muted">{t("tasks.free")}</span>
  if (task.status === "completed") return <span className="text-ink-muted">{t("tasks.expired")}</span>
  return null
}

const taskOutcome = (task: TaskRecord): { savings: string | null; scale: TaskRecord["scale"] } => ({
  savings:
    task.kind === "compress" && task.status === "completed" && task.compressed_size !== null && !task.no_gain
      ? formatSavings(savingsPercent(task.original_size, task.compressed_size))
      : null,
  scale: task.kind === "upscale" && task.status === "completed" ? task.scale : null,
})

const OutcomeBadge = ({ task, showFallback = false }: { task: TaskRecord; showFallback?: boolean }) => {
  const { savings, scale } = taskOutcome(task)
  if (scale !== null) {
    return (
      <span className="inline-flex shrink-0 rounded-pill border-thin border-feature-border bg-feature-soft px-2 py-0.5 font-mono text-micro font-bold tabular-nums text-feature">
        ×{scale === "x2" ? 2 : 4}
      </span>
    )
  }
  if (savings !== null) {
    return (
      <span className="inline-flex shrink-0 rounded-pill border-thin border-success-border bg-success-soft px-2 py-0.5 font-mono text-micro font-bold tabular-nums text-success">
        {savings}
      </span>
    )
  }
  if (showFallback) return <span className="text-ink-muted">—</span>
  return null
}

const MobileAction = ({ task }: { task: TaskRecord }) => {
  const { t } = useI18n()
  if (task.downloadable && task.compressed_url) {
    return (
      <a
        href={task.compressed_url}
        download={outputFileName(task.original_name, task.output_format)}
        className="ml-auto inline-flex min-h-control shrink-0 items-center justify-center gap-1.5 rounded-sm border-thin border-brand-border bg-brand-soft px-4 text-ui font-semibold text-brand transition-colors hover:bg-brand hover:text-surface"
      >
        <DownloadIcon className="size-4" />
        {t("tasks.download")}
      </a>
    )
  }
  if (task.status === "failed") return <span className="ml-auto text-label text-ink-muted">{t("tasks.free")}</span>
  if (task.status === "completed") return <span className="ml-auto text-label text-ink-muted">{t("tasks.expired")}</span>
  return null
}

export const TaskMobileCard = ({ task }: { task: TaskRecord }) => {
  const { locale, t } = useI18n()
  return (
    <li className="flex flex-col gap-3 rounded-md border-thin border-border bg-surface-muted p-4">
      <div className="flex items-start justify-between gap-2.5">
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
          <span className="break-all font-mono text-ui font-semibold text-ink">{task.original_name}</span>
          {task.target_format && (
            <span className="inline-flex shrink-0 rounded-xs bg-brand-soft px-1.5 py-0.5 font-mono text-micro font-bold text-brand">
              → {task.target_format.toUpperCase()}
            </span>
          )}
        </div>
        <OutcomeBadge task={task} />
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2 text-label-sm">
        <span className="font-mono font-medium tabular-nums text-ink-secondary">
          <SizeCell task={task} />
        </span>
        <div className="flex items-center gap-2">
          <span className="inline-flex rounded-xs border-thin border-border bg-surface px-2 py-0.5 text-micro font-medium text-ink-secondary">
            {t(sourceLabelKeys[task.source])}
          </span>
          <span className="font-mono tabular-nums text-ink-muted">{formatUnixRelative(task.created_at, locale)}</span>
        </div>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2.5 border-t-thin border-border pt-2.5">
        <span className="inline-flex items-center gap-1.5 text-label text-ink-secondary">
          <span className={cx("size-2 shrink-0 rounded-pill", statusDot(task))} aria-hidden="true" />
          <span>{statusText(task, t)}</span>
        </span>
        <MobileAction task={task} />
      </div>
    </li>
  )
}

export const TaskRow = ({ task }: { task: TaskRecord }) => {
  const { locale, t } = useI18n()
  return (
    <tr>
      <Td className="whitespace-nowrap font-mono tabular-nums text-ink-muted">
        {formatUnixRelative(task.created_at, locale)}
      </Td>
      <Td className="max-w-sidebar truncate font-mono font-medium" title={task.original_name}>
        {task.original_name}
        {task.target_format && (
          <span className="ml-2 rounded-xs bg-brand-soft px-1.5 py-0.5 text-micro font-bold text-brand">
            → {task.target_format.toUpperCase()}
          </span>
        )}
      </Td>
      <Td className="whitespace-nowrap font-mono tabular-nums text-ink-secondary">
        <SizeCell task={task} />
      </Td>
      <Td className="whitespace-nowrap font-mono tabular-nums">
        <OutcomeBadge task={task} showFallback />
      </Td>
      <Td className="whitespace-nowrap">
        <span className="inline-flex rounded-xs bg-surface-subtle px-2 py-0.5 text-label-sm font-medium text-ink-secondary">
          {t(sourceLabelKeys[task.source])}
        </span>
      </Td>
      <Td className="whitespace-nowrap">
        <span className="inline-flex items-center gap-1.5 text-ink-secondary">
          <span className={cx("size-2 rounded-pill", statusDot(task))} aria-hidden="true" />
          {statusText(task, t)}
        </span>
      </Td>
      <Td className="whitespace-nowrap text-right">
        <ActionCell task={task} />
      </Td>
    </tr>
  )
}

export const TasksCard = ({ retentionHours }: { retentionHours: number }) => {
  const { t } = useI18n()
  const [tasks, setTasks] = useState<TaskRecord[] | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    let cancelled = false
    listTasks()
      .then((list) => {
        if (!cancelled) setTasks(list)
      })
      .catch((loadError: unknown) => {
        if (!cancelled) setError(errorMessage(loadError, t("tasks.error.load")))
      })
    return () => {
      cancelled = true
    }
  }, [t])

  return (
    <section
      aria-label={t("tasks.aria")}
      className="flex flex-col gap-4 rounded-lg border-thin border-border bg-surface p-5 shadow-card md:p-6"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Eyebrow>{t("tasks.title")}</Eyebrow>
        <p className="text-label text-ink-muted">{t("tasks.retention", { hours: retentionHours })}</p>
      </div>
      {error && <Notice tone="error">{error}</Notice>}
      <div className="lg:hidden">
        {tasks === null && !error && (
          <p className="rounded-md border-thin border-border bg-surface-muted px-4 py-3.5 text-ui text-ink-secondary">
            {t("tasks.loading")}
          </p>
        )}
        {tasks !== null && tasks.length === 0 && (
          <p className="rounded-md border-thin border-border bg-surface-muted px-4 py-3.5 text-ui text-ink-secondary">
            {t("tasks.empty")}
          </p>
        )}
        {tasks !== null && tasks.length > 0 && (
          <ul aria-label={t("tasks.tableAria")} className="flex flex-col gap-3">
            {tasks.map((task) => (
              <TaskMobileCard key={task.task_id} task={task} />
            ))}
          </ul>
        )}
      </div>
      <div className="hidden lg:block">
        <Table label={t("tasks.tableAria")}>
          <thead>
            <tr>
              <Th>{t("tasks.col.time")}</Th>
              <Th>{t("tasks.col.file")}</Th>
              <Th>{t("tasks.col.size")}</Th>
              <Th>{t("tasks.col.savings")}</Th>
              <Th>{t("tasks.col.source")}</Th>
              <Th>{t("tasks.col.status")}</Th>
              <Th>
                <span className="sr-only">{t("tasks.col.actions")}</span>
              </Th>
            </tr>
          </thead>
          <tbody>
            {tasks === null && !error && (
              <tr>
                <Td colSpan={7} className="text-ink-secondary">
                  {t("tasks.loading")}
                </Td>
              </tr>
            )}
            {tasks !== null && tasks.length === 0 && (
              <tr>
                <Td colSpan={7} className="text-ink-secondary">
                  {t("tasks.empty")}
                </Td>
              </tr>
            )}
            {tasks?.map((task) => (
              <TaskRow key={task.task_id} task={task} />
            ))}
          </tbody>
        </Table>
      </div>
    </section>
  )
}
