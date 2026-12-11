import { Link } from "react-router"
import { fetchCompressedBlob } from "../../api/client.ts"
import { usePageMeta } from "../../app/usePageMeta.ts"
import { LinkButton } from "../../components/Button.tsx"
import { Container } from "../../components/Container.tsx"
import { Notice } from "../../components/Notice.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import { localizedPath } from "../../i18n/locale.ts"
import { downloadAllAsZip, openLinkInBrowser, saveBlobInBrowser } from "../../lib/download.ts"
import { useSession } from "../../session/sessionContext.ts"
import { downloadableItems } from "./compressorRules.ts"
import { Dropzone } from "./Dropzone.tsx"
import { IntegrationTeaser } from "./IntegrationTeaser.tsx"
import { OutputPicker } from "./OutputPicker.tsx"
import { QuotaChip } from "./QuotaChip.tsx"
import { ResultsBoard } from "./ResultsBoard.tsx"
import { useCompressor } from "./useCompressor.ts"

const Hero = () => {
  const { t } = useI18n()
  return (
    <section className="flex flex-col items-start gap-3 pb-6 pt-7 md:items-center md:gap-4 md:pb-8 md:pt-12 md:text-center">
      <div className="hidden items-center gap-2 rounded-pill border-thin border-brand-border bg-surface py-1 pl-1.5 pr-3.5 text-label text-ink-secondary shadow-xs sm:inline-flex">
        <span className="rounded-pill bg-brand-soft px-2.5 py-0.5 text-label-sm font-bold text-brand">
          {t("home.badge")}
        </span>
        <span>{t("home.badgeNote")}</span>
      </div>
      <span className="inline-flex rounded-pill border-thin border-brand-border bg-brand-soft px-3 py-1 text-label-sm font-semibold text-brand sm:hidden">
        {t("home.badgeMobile")}
      </span>
      <h1 className="max-w-prose font-display text-hero-mobile font-extrabold tracking-hero text-balance text-ink md:text-hero">
        {t("home.title.lead")}
        <br className="sm:hidden" />
        <span className="text-brand-gradient">{t("home.title.accent")}</span>
      </h1>
      <p className="max-w-board text-ui text-balance text-ink-secondary md:text-body">{t("home.subtitle")}</p>
    </section>
  )
}

const QuotaExhaustedNotice = ({ anonymous }: { anonymous: boolean }) => {
  const { locale, t } = useI18n()
  return (
    <Notice tone="warning">
      <p className="font-semibold text-ink">{anonymous ? t("home.quota.anonymous.lead") : t("home.quota.account.lead")}</p>
      <p className="mt-1 text-ink-secondary">{anonymous ? t("home.quota.anonymous.body") : t("home.quota.account.body")}</p>
      {anonymous && (
        <div className="mt-3">
          <LinkButton to={localizedPath("/login", locale)} variant="primary" size="md">
            {t("home.quota.anonymous.action")}
          </LinkButton>
        </div>
      )}
    </Notice>
  )
}

const LOW_QUOTA_THRESHOLD = 2

const LowQuotaNotice = ({ anonymous, remaining }: { anonymous: boolean; remaining: number }) => {
  const { locale, t } = useI18n()
  if (!anonymous) {
    return (
      <Notice tone="info">
        <p>{t("quota.low.account", { remaining, count: remaining })}</p>
      </Notice>
    )
  }
  return (
    <Notice tone="info">
      <p>
        {t("quota.low.anon", { remaining, count: remaining })}{" "}
        <Link to={localizedPath("/login", locale)} className="font-semibold text-brand hover:text-brand-hover">
          {t("quota.low.anon.action")}
        </Link>
      </p>
    </Notice>
  )
}

export const HomePage = () => {
  usePageMeta("home")
  const { t } = useI18n()
  const { me } = useSession()
  const compressor = useCompressor()
  const anonymous = me?.subject !== "account"
  const remaining = me?.quota.remaining ?? null
  const exhausted = compressor.quotaExhausted || remaining === 0
  const lowQuota = !exhausted && remaining !== null && remaining <= LOW_QUOTA_THRESHOLD

  const handleDownloadAll = async () => {
    const items = downloadableItems(compressor.items)
    if (items.length === 0) return
    compressor.setDownloading(true)
    try {
      await downloadAllAsZip(items, {
        fetchBlob: fetchCompressedBlob,
        saveBlob: saveBlobInBrowser,
        openLink: openLinkInBrowser,
      })
    } finally {
      compressor.setDownloading(false)
    }
  }

  return (
    <div className="bg-hero-glow">
      <Container>
        <Hero />
        <div className="mx-auto flex w-full max-w-board flex-col gap-4 md:gap-5">
          <div className="flex flex-col rounded-xl border-thin border-border bg-surface p-2.5 shadow-hero md:p-3">
            <Dropzone onFiles={compressor.addFiles} maxFileSize={me?.plan.max_file_size ?? null}>
              <QuotaChip />
            </Dropzone>
            <OutputPicker value={compressor.output} onChange={compressor.setOutput} />
          </div>
          {exhausted ? (
            <QuotaExhaustedNotice anonymous={anonymous} />
          ) : (
            lowQuota && <LowQuotaNotice anonymous={anonymous} remaining={remaining} />
          )}
          {compressor.batchNotice && (
            <Notice tone="info" onDismiss={compressor.dismissNotices}>
              {compressor.batchNotice}
            </Notice>
          )}
          {compressor.rejected.length > 0 && (
            <Notice tone="error" onDismiss={compressor.dismissNotices}>
              <p className="font-semibold">{t("home.rejected.title")}</p>
              <ul className="mt-1 flex flex-col gap-0.5">
                {compressor.rejected.map((file) => (
                  <li key={`${file.name}-${file.reason}`} className="flex min-w-0 gap-2">
                    <span className="truncate font-mono">{file.name}</span>
                    <span className="shrink-0 text-ink-secondary">{file.reason}</span>
                  </li>
                ))}
              </ul>
            </Notice>
          )}
          {compressor.items.length > 0 && (
            <ResultsBoard
              items={compressor.items}
              summary={compressor.summary}
              retentionHours={me?.plan.retention_hours ?? null}
              downloading={compressor.downloading}
              onDownloadAll={handleDownloadAll}
            />
          )}
        </div>
      </Container>
      <IntegrationTeaser />
    </div>
  )
}
