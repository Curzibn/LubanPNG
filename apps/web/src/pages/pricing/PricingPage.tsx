import { Link } from "react-router"
import { usePageMeta } from "../../app/usePageMeta.ts"
import { LinkButton } from "../../components/Button.tsx"
import { Container } from "../../components/Container.tsx"
import { ArrowRightIcon, CheckIcon } from "../../components/icons.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import { localizedPath } from "../../i18n/locale.ts"
import { cx } from "../../lib/cx.ts"
import {
  plans,
  pricingCountingRules,
  pricingEntries,
  pricingFaqs,
  type CountingRule,
  type PlanCard,
} from "../../lib/pricingData.ts"

const ruleRowClass: Record<CountingRule["tone"], string> = {
  success: "border-success-border bg-success-soft",
  neutral: "border-border bg-surface-subtle",
  feature: "border-feature-border bg-feature-soft",
}

const ruleCountClass: Record<CountingRule["tone"], string> = {
  success: "text-success",
  neutral: "text-ink",
  feature: "text-feature",
}

const PlanCardView = ({ plan }: { plan: PlanCard }) => {
  const { locale, t } = useI18n()
  return (
    <article
      aria-labelledby={`plan-${plan.id}`}
      className="flex flex-col gap-6 rounded-lg border-frame border-brand bg-surface p-6 text-ink shadow-card md:p-8"
    >
      <div className="flex flex-col gap-2">
        <div className="flex items-baseline justify-between gap-4">
          <span className="rounded-pill bg-brand-soft px-3 py-1 text-label-sm font-bold text-brand">
            {t(plan.eyebrowKey)}
          </span>
          <span id={`plan-${plan.id}`} className="font-mono text-price font-extrabold leading-none text-ink tabular-nums">
            {t(plan.priceKey)}
          </span>
        </div>
        <p className="pt-1 text-ui text-ink-secondary">{t(plan.descriptionKey)}</p>
      </div>
      <ul className="flex flex-col gap-3 text-ui leading-normal text-ink md:text-body">
        {plan.featureKeys.map((featureKey) => (
          <li key={featureKey} className="flex items-start gap-2.5">
            <CheckIcon label={t("pricing.included")} className="mt-0.5 size-4.5 shrink-0 text-success" />
            <span>{t(featureKey)}</span>
          </li>
        ))}
      </ul>
      <LinkButton to={localizedPath("/", locale)} variant="primary" size="lg" className="mt-auto w-full">
        {t("pricing.start")}
        <ArrowRightIcon className="size-4" />
      </LinkButton>
    </article>
  )
}

const CountingRulesCard = () => {
  const { locale, t } = useI18n()
  return (
    <section
      aria-labelledby="counting-rules-title"
      className="flex flex-col gap-5 rounded-lg border-thin border-border bg-surface p-6 shadow-card md:p-8"
    >
      <h2 id="counting-rules-title" className="font-display text-heading-sm font-bold tracking-tight text-ink md:text-heading">
        {t("pricing.rules.title")}
      </h2>
      <ul className="flex flex-col gap-2.5">
        {pricingCountingRules.map((rule) => (
          <li
            key={rule.labelKey}
            className={cx(
              "flex items-center justify-between gap-3 rounded-sm border-thin px-4 py-3 text-ui",
              ruleRowClass[rule.tone],
            )}
          >
            <span className="font-medium text-ink">{t(rule.labelKey)}</span>
            <span className={cx("shrink-0 font-mono text-ui font-bold tabular-nums", ruleCountClass[rule.tone])}>
              {t(rule.countKey)}
            </span>
          </li>
        ))}
      </ul>
      <div className="mt-auto flex flex-col gap-2.5 border-t-thin border-border-subtle pt-4">
        <p className="text-label font-medium text-ink-muted">{t("pricing.entry.lead")}</p>
        <div className="flex flex-wrap gap-2">
          {pricingEntries.map((entry) => (
            <Link
              key={entry.key}
              to={localizedPath(entry.to, locale)}
              className="inline-flex min-h-control items-center gap-1 rounded-sm border-thin border-brand-border bg-brand-soft px-3 text-label font-semibold text-brand transition-colors hover:border-brand hover:bg-brand hover:text-surface md:min-h-control-xs"
            >
              {t(entry.key)}
              <ArrowRightIcon className="size-3.5" />
            </Link>
          ))}
        </div>
      </div>
    </section>
  )
}

export const PricingPage = () => {
  const { t } = useI18n()
  usePageMeta("pricing")
  return (
    <div className="bg-hero-glow">
      <Container>
        <section className="flex flex-col items-start gap-3.5 pb-8 pt-8 md:items-center md:pb-12 md:pt-14 md:text-center">
          <span className="inline-flex rounded-pill border-thin border-brand-border bg-brand-soft px-3 py-1 text-label-sm font-bold text-brand">
            {t("pricing.badge")}
          </span>
          <h1 className="font-display text-page-mobile font-extrabold tracking-heading text-ink md:text-page">
            {t("pricing.title")}
          </h1>
          <p className="max-w-lede text-ui text-pretty text-ink-secondary md:text-body">{t("pricing.lede")}</p>
        </section>
        <div className="mx-auto grid w-full max-w-board grid-cols-1 gap-5 md:grid-cols-2 md:gap-6">
          {plans.map((plan) => (
            <PlanCardView key={plan.id} plan={plan} />
          ))}
          <CountingRulesCard />
        </div>
        <section
          aria-label={t("pricing.faq.aria")}
          className="mx-auto grid w-full max-w-board grid-cols-1 gap-4 pt-12 md:grid-cols-2 md:pt-16 lg:grid-cols-3"
        >
          {pricingFaqs.map((faq) => (
            <div
              key={faq.questionKey}
              className="flex flex-col gap-2 rounded-lg border-thin border-border bg-surface p-5 shadow-xs md:p-6"
            >
              <h2 className="text-ui-lg font-bold text-ink">{t(faq.questionKey)}</h2>
              <p className="text-ui leading-relaxed text-ink-secondary">{t(faq.answerKey)}</p>
            </div>
          ))}
        </section>
      </Container>
    </div>
  )
}
