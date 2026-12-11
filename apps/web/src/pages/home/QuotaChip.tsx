import { Link } from "react-router"
import { ArrowRightIcon } from "../../components/icons.tsx"
import { QuotaRing } from "../../components/QuotaRing.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import { localizedPath } from "../../i18n/locale.ts"
import { useSession } from "../../session/sessionContext.ts"

const MONTHLY_QUOTA_AFTER_LOGIN = 50

export const QuotaChip = () => {
  const { locale, t } = useI18n()
  const { me, status } = useSession()
  if (status === "loading") {
    return <p className="mt-1 text-label text-ink-muted">{t("quota.loading")}</p>
  }
  if (!me) {
    return <p className="mt-1 text-label text-ink-muted">{t("quota.unavailable")}</p>
  }
  const { limit, remaining } = me.quota
  const anonymous = me.subject !== "account"
  const ringLabel = anonymous
    ? t("quota.ring.today", { limit, remaining })
    : t("quota.ring.month", { limit, remaining })
  return (
    <div className="mt-1 inline-flex flex-wrap items-center justify-center gap-x-2.5 gap-y-1 rounded-pill border-thin border-border bg-surface px-3.5 py-1.5 text-label text-ink-secondary shadow-xs">
      <span className="inline-flex items-center gap-2 tabular-nums">
        <QuotaRing remaining={remaining} limit={limit} label={ringLabel} />
        {anonymous ? (
          <span>
            {t("quota.anon.lead", { limit })}{" "}
            <strong className="font-semibold text-ink">{t("quota.anon.strong", { remaining })}</strong>
          </span>
        ) : (
          <span>
            {t("quota.month.lead")}{" "}
            <strong className="font-semibold text-ink">{t("quota.month.strong", { remaining })}</strong>
          </span>
        )}
      </span>
      {anonymous && (
        <>
          <span aria-hidden="true" className="hidden text-border-strong sm:inline">
            |
          </span>
          <Link
            to={localizedPath("/login", locale)}
            className="inline-flex min-h-control items-center gap-1 font-semibold text-brand transition-colors hover:text-brand-hover md:min-h-0"
          >
            {t("quota.signIn", { count: MONTHLY_QUOTA_AFTER_LOGIN })}
            <ArrowRightIcon className="size-3.5" />
          </Link>
        </>
      )}
    </div>
  )
}
