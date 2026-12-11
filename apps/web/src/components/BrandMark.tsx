import { useId } from "react"
import { Link } from "react-router"
import { useI18n } from "../i18n/I18nProvider.tsx"
import { localizedPath } from "../i18n/locale.ts"
import { cx } from "../lib/cx.ts"

type MarkSize = "header" | "footer"

const markClass: Record<MarkSize, string> = {
  header: "size-7 md:size-8",
  footer: "size-6",
}

export const BrandMark = ({ size = "header", className }: { size?: MarkSize; className?: string }) => {
  const gradientId = useId()
  return (
    <svg
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
      className={cx("shrink-0", markClass[size], className)}
    >
      <defs>
        <linearGradient id={gradientId} x1="0" y1="0" x2="32" y2="32" gradientUnits="userSpaceOnUse">
          <stop style={{ stopColor: "var(--color-brand)" }} />
          <stop offset="1" style={{ stopColor: "var(--color-brand-cyan)" }} />
        </linearGradient>
      </defs>
      <rect width="32" height="32" rx="9" fill={`url(#${gradientId})`} />
      <rect
        x="6.5"
        y="6.5"
        width="13.5"
        height="13.5"
        rx="3.5"
        strokeWidth="2"
        strokeOpacity="0.55"
        className="stroke-surface"
      />
      <rect x="12" y="12" width="13.5" height="13.5" rx="3.5" className="fill-surface" />
      <path
        d="M16.5 18.75L18.75 21L22.25 16.75"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        className="stroke-brand"
      />
    </svg>
  )
}

export const Wordmark = ({ className }: { className?: string }) => (
  <span className={cx("font-display font-extrabold tracking-heading text-ink", className)}>LubanPNG</span>
)

export const BrandLink = () => {
  const { locale, t } = useI18n()
  return (
    <Link to={localizedPath("/", locale)} className="flex items-center gap-2.5" aria-label={t("brand.homeAria")}>
      <BrandMark />
      <Wordmark className="text-ui-lg leading-none md:text-heading-sm" />
    </Link>
  )
}
