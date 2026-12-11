import { usePageMeta } from "../app/usePageMeta.ts"
import { LinkButton } from "../components/Button.tsx"
import { Container } from "../components/Container.tsx"
import { ArrowRightIcon } from "../components/icons.tsx"
import { useI18n } from "../i18n/I18nProvider.tsx"
import { localizedPath } from "../i18n/locale.ts"

export const NotFoundPage = () => {
  const { locale, t } = useI18n()
  usePageMeta("notFound")
  return (
    <div className="flex flex-1 flex-col justify-center bg-hero-glow">
      <Container className="py-12 md:py-20">
        <div className="mx-auto flex w-full max-w-lede flex-col items-center gap-4 rounded-lg border-thin border-border bg-surface px-6 py-12 text-center shadow-card md:py-16">
          <p className="font-mono text-notfound font-extrabold leading-none tracking-hero text-brand-gradient">404</p>
          <h1 className="font-display text-page-mobile font-extrabold tracking-heading text-ink md:text-page">
            {t("nf.title")}
          </h1>
          <p className="max-w-card text-body text-ink-secondary">{t("nf.body")}</p>
          <LinkButton to={localizedPath("/", locale)} variant="primary" size="md" className="mt-2">
            {t("nf.back")}
            <ArrowRightIcon className="size-4" />
          </LinkButton>
        </div>
      </Container>
    </div>
  )
}
