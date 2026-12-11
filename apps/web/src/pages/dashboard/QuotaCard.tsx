import type { Me } from "../../api/client.ts"
import { Eyebrow } from "../../components/Eyebrow.tsx"
import { QuotaRing } from "../../components/QuotaRing.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import { formatResetTime } from "../../lib/format.ts"

export const QuotaCard = ({ me }: { me: Me }) => {
  const { locale, t } = useI18n()
  const { quota, plan } = me
  const periodLabel = plan.period === "day" ? t("dash.quota.today") : t("dash.quota.month")
  const reset = formatResetTime(quota.resets_at, locale)
  return (
    <section
      aria-label={periodLabel}
      className="flex flex-col gap-5 rounded-lg border-thin border-border bg-surface p-5 shadow-card md:p-6"
    >
      <Eyebrow>{periodLabel}</Eyebrow>
      <div className="flex flex-1 flex-row items-center gap-5 lg:flex-col lg:justify-center lg:text-center">
        <QuotaRing
          variant="card"
          remaining={quota.remaining}
          limit={quota.limit}
          label={t("dash.quota.ring", { remaining: quota.remaining, limit: quota.limit })}
          caption={t("dash.quota.caption", { limit: quota.limit })}
        />
        <div className="flex flex-col gap-1.5 text-ui leading-relaxed tabular-nums">
          <p className="font-semibold text-ink">{t("dash.quota.used", { used: quota.used, remaining: quota.remaining })}</p>
          {reset && <p className="text-label text-ink-muted">{t("dash.quota.reset", { time: reset })}</p>}
        </div>
      </div>
    </section>
  )
}
