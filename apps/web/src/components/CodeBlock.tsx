import { useEffect, useRef, useState, type ReactNode } from "react"
import { useI18n } from "../i18n/I18nProvider.tsx"
import { cx } from "../lib/cx.ts"
import { CheckIcon, CopyIcon } from "./icons.tsx"

export type CodeTone = "dark" | "light"

const containerTone: Record<CodeTone, string> = {
  dark: "border-code-border bg-code-bg text-code-text",
  light: "border-border bg-surface text-ink",
}

const headerTone: Record<CodeTone, string> = {
  dark: "border-code-border bg-code-panel text-code-muted",
  light: "border-border bg-surface-muted text-ink-muted",
}

const copyTone: Record<CodeTone, string> = {
  dark: "border-code-border bg-code-action text-code-text hover:bg-code-action-hover",
  light: "border-border-strong bg-surface text-ink-secondary hover:border-ink hover:text-ink",
}

export const CodeBlock = ({
  children,
  tone = "dark",
  className,
  label,
  headerLeft,
  footer,
}: {
  children: ReactNode
  tone?: CodeTone
  className?: string
  label?: string
  headerLeft?: ReactNode
  footer?: ReactNode
}) => {
  const { t } = useI18n()
  const preRef = useRef<HTMLPreElement>(null)
  const [copied, setCopied] = useState(false)

  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), 2000)
    return () => clearTimeout(timer)
  }, [copied])

  const handleCopy = async () => {
    const text = preRef.current?.textContent
    if (!text) return
    try {
      await navigator.clipboard.writeText(text)
      setCopied(true)
    } catch {
      setCopied(false)
    }
  }

  return (
    <div className={cx("flex flex-col overflow-hidden rounded-md border-thin shadow-xs", containerTone[tone], className)}>
      <div className={cx("flex items-center justify-between gap-3 border-b-thin px-4 py-2.5", headerTone[tone])}>
        <div className="min-w-0 flex-1">
          {headerLeft ?? (label && <span className="block truncate font-mono text-label-sm">{label}</span>)}
        </div>
        <button
          type="button"
          onClick={handleCopy}
          className={cx(
            "inline-flex h-control-xs shrink-0 cursor-pointer items-center gap-1.5 rounded-xs border-thin px-2.5 text-label-sm font-medium transition-colors",
            copyTone[tone],
          )}
        >
          {copied ? <CheckIcon className="size-3.5" /> : <CopyIcon className="size-3.5" />}
          {copied ? t("code.copied") : t("code.copy")}
        </button>
      </div>
      <pre ref={preRef} aria-label={label} className="overflow-x-auto whitespace-pre px-4 py-4 font-mono text-code">
        <code>{children}</code>
      </pre>
      {footer}
    </div>
  )
}
