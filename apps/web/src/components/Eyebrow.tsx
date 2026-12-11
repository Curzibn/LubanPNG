import type { ReactNode } from "react"
import { cx } from "../lib/cx.ts"

type EyebrowTone = "muted" | "brand" | "feature" | "code"
type EyebrowSize = "sm" | "md" | "responsive"

const toneClass: Record<EyebrowTone, string> = {
  muted: "text-ink-muted",
  brand: "text-brand",
  feature: "text-feature",
  code: "text-code-muted",
}

const sizeClass: Record<EyebrowSize, string> = {
  sm: "text-label-sm",
  md: "text-label",
  responsive: "text-label-sm md:text-label",
}

export const Eyebrow = ({
  children,
  tone = "muted",
  size = "md",
  className,
}: {
  children: ReactNode
  tone?: EyebrowTone
  size?: EyebrowSize
  className?: string
}) => (
  <p className={cx("font-mono font-semibold tracking-eyebrow", sizeClass[size], toneClass[tone], className)}>
    {children}
  </p>
)
