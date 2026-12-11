import { useEffect, useState, type ReactNode } from "react"
import { usePageMeta } from "../../app/usePageMeta.ts"
import { CodeBlock } from "../../components/CodeBlock.tsx"
import { Container } from "../../components/Container.tsx"
import { Eyebrow } from "../../components/Eyebrow.tsx"
import { ExternalLinkIcon } from "../../components/icons.tsx"
import { Table, Td, Th } from "../../components/Table.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import type { MessageKey } from "../../i18n/messages.ts"
import {
  agentChannelRows,
  cliRows,
  convertSample,
  developerFaqs,
  downloadSample,
  endpointRows,
  errorRows,
  formatRows,
  quotaHeadersSample,
  statusSample,
  upscaleLimitRows,
  upscaleSample,
  upscaleStatusSample,
  uploadSample,
} from "../../lib/apiDocs.ts"
import { CLI_INSTALL_COMMAND } from "../../lib/cliRelease.ts"
import { cx } from "../../lib/cx.ts"

const sections = [
  { id: "auth", labelKey: "dev.section.auth" },
  { id: "quickstart", labelKey: "dev.section.quickstart" },
  { id: "endpoints", labelKey: "dev.section.endpoints" },
  { id: "convert", labelKey: "dev.section.convert" },
  { id: "upscale", labelKey: "dev.section.upscale" },
  { id: "quota", labelKey: "dev.section.quota" },
  { id: "agents", labelKey: "dev.section.agents" },
  { id: "cli", labelKey: "dev.section.cli" },
  { id: "faq", labelKey: "dev.faq.title" },
] as const satisfies ReadonlyArray<{ id: string; labelKey: MessageKey }>

type SectionId = (typeof sections)[number]["id"]

const ACTIVE_OFFSET = 160
const FIRST_SECTION: SectionId = "auth"
const LAST_SECTION: SectionId = "faq"

const scrolledToBottom = (): boolean =>
  window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 1

const useActiveSection = (): SectionId => {
  const [active, setActive] = useState<SectionId>(FIRST_SECTION)
  useEffect(() => {
    let frame = 0
    const measure = () => {
      frame = 0
      if (scrolledToBottom()) {
        setActive(LAST_SECTION)
        return
      }
      let current: SectionId = FIRST_SECTION
      for (const section of sections) {
        const element = document.getElementById(section.id)
        if (element && element.getBoundingClientRect().top <= ACTIVE_OFFSET) current = section.id
      }
      setActive(current)
    }
    const schedule = () => {
      if (frame === 0) frame = requestAnimationFrame(measure)
    }
    measure()
    window.addEventListener("scroll", schedule, { passive: true })
    window.addEventListener("resize", schedule)
    return () => {
      window.removeEventListener("scroll", schedule)
      window.removeEventListener("resize", schedule)
      if (frame !== 0) cancelAnimationFrame(frame)
    }
  }, [])
  return active
}

const methodBadgeClass = (method: string): string => {
  switch (method) {
    case "POST":
      return "bg-brand-soft text-brand"
    case "GET":
      return "bg-success-soft text-success"
    case "DELETE":
      return "bg-danger-soft text-danger"
    default:
      return "bg-surface-subtle text-ink-secondary"
  }
}

const Sidebar = ({ active }: { active: SectionId }) => {
  const { t } = useI18n()
  return (
    <nav aria-label={t("dev.toc.aria")} className="flex flex-col gap-2 lg:sticky lg:top-20 lg:self-start">
      <Eyebrow size="sm" className="hidden px-3 pb-1 lg:block">
        {t("dev.toc")}
      </Eyebrow>
      <div className="-mx-4 flex gap-1.5 overflow-x-auto px-4 pb-1 lg:mx-0 lg:flex-col lg:gap-1 lg:overflow-visible lg:px-0 lg:pb-0">
        {sections.map((section) => (
          <a
            key={section.id}
            href={`#${section.id}`}
            aria-current={active === section.id ? "location" : undefined}
            className={cx(
              "inline-flex min-h-control shrink-0 items-center whitespace-nowrap rounded-pill px-3.5 text-label font-medium transition-colors lg:min-h-0 lg:rounded-sm lg:px-3 lg:py-2 lg:text-ui",
              active === section.id
                ? "bg-brand-soft font-semibold text-brand"
                : "border-thin border-border bg-surface text-ink-secondary hover:bg-surface-subtle hover:text-ink lg:border-0 lg:bg-transparent",
            )}
          >
            {t(section.labelKey)}
          </a>
        ))}
      </div>
      <a
        href="/swagger-ui"
        target="_blank"
        rel="noreferrer"
        className="inline-flex min-h-control w-fit items-center gap-1.5 text-ui font-semibold text-brand transition-colors hover:text-brand-hover lg:mt-3 lg:min-h-0 lg:px-3 lg:py-2"
      >
        {t("dev.openapi")}
        <ExternalLinkIcon label={t("dev.external")} className="size-3.5" />
      </a>
    </nav>
  )
}

const Section = ({ id, title, children }: { id: SectionId; title: string; children: ReactNode }) => (
  <section id={id} aria-labelledby={`${id}-title`} className="flex scroll-mt-20 flex-col gap-4">
    <h2 id={`${id}-title`} className="font-display text-heading-sm font-bold tracking-tight text-ink md:text-heading">
      {title}
    </h2>
    {children}
  </section>
)

const Step = ({ number, children }: { number: number; children: ReactNode }) => (
  <p className="flex items-center gap-3">
    <span className="inline-flex size-6 shrink-0 items-center justify-center rounded-pill bg-brand-soft font-mono text-label-sm font-bold text-brand tabular-nums">
      {number}
    </span>
    <span className="text-body font-medium text-ink">{children}</span>
  </p>
)

const Prose = ({ children }: { children: ReactNode }) => <p className="text-body leading-relaxed text-ink-secondary">{children}</p>

export const DevelopersPage = () => {
  const { t } = useI18n()
  usePageMeta("developers")
  const active = useActiveSection()
  const origin = window.location.origin
  return (
    <Container className="pt-8 md:pt-12">
      <div className="flex flex-col gap-6 lg:grid lg:grid-developers lg:gap-14">
        <Sidebar active={active} />
        <div className="flex min-w-0 max-w-prose flex-col gap-10 md:gap-14">
          <header className="flex flex-col gap-3">
            <h1 className="font-display text-page-mobile font-extrabold tracking-heading text-ink md:text-page">
              {t("dev.title")}
            </h1>
            <p className="text-body leading-relaxed text-ink-secondary md:text-body-lg">{t("dev.intro")}</p>
          </header>

          <Section id="auth" title={t("dev.section.auth")}>
            <Prose>{t("dev.auth.body")}</Prose>
            <CodeBlock label={t("dev.auth.codeLabel")}>Authorization: Bearer lp_live_a8f3k2…</CodeBlock>
          </Section>

          <Section id="quickstart" title={t("dev.section.quickstart")}>
            <div className="flex flex-col gap-4">
              <Step number={1}>{t("dev.step1")}</Step>
              <CodeBlock label={t("dev.code.upload")}>{uploadSample(origin)}</CodeBlock>
              <Step number={2}>{t("dev.step2")}</Step>
              <CodeBlock label={t("dev.code.status")}>{statusSample(origin)}</CodeBlock>
              <Step number={3}>{t("dev.step3")}</Step>
              <CodeBlock label={t("dev.code.download")}>{downloadSample(origin)}</CodeBlock>
            </div>
          </Section>

          <Section id="endpoints" title={t("dev.section.endpoints")}>
            <Table label={t("dev.endpoints.aria")}>
              <thead>
                <tr>
                  <Th>{t("dev.endpoints.method")}</Th>
                  <Th>{t("dev.endpoints.path")}</Th>
                  <Th>{t("dev.endpoints.auth")}</Th>
                </tr>
              </thead>
              <tbody>
                {endpointRows.map((row) => (
                  <tr key={`${row.method} ${row.path}`}>
                    <Td className="whitespace-nowrap">
                      <span className={cx("inline-flex rounded-xs px-2 py-0.5 font-mono text-micro font-bold", methodBadgeClass(row.method))}>
                        {row.method}
                      </span>
                    </Td>
                    <Td>
                      <span className="font-mono font-medium text-ink">{row.path}</span>
                      <span className="text-ink-secondary"> · {t(row.purposeKey)}</span>
                    </Td>
                    <Td className="whitespace-nowrap text-ink-secondary">{t(row.authKey)}</Td>
                  </tr>
                ))}
              </tbody>
            </Table>
          </Section>

          <Section id="convert" title={t("dev.section.convert")}>
            <Prose>{t("dev.convert.body")}</Prose>
            <CodeBlock label={t("dev.convert.codeLabel")}>{convertSample(origin)}</CodeBlock>
            <Table label={t("dev.formats.aria")}>
              <thead>
                <tr>
                  <Th>{t("dev.formats.format")}</Th>
                  <Th>{t("dev.formats.input")}</Th>
                  <Th>{t("dev.formats.output")}</Th>
                  <Th>{t("dev.formats.note")}</Th>
                </tr>
              </thead>
              <tbody>
                {formatRows.map((row) => (
                  <tr key={row.format}>
                    <Td className="whitespace-nowrap font-mono font-medium">{row.format}</Td>
                    <Td className="whitespace-nowrap">{t(row.inputKey)}</Td>
                    <Td className="whitespace-nowrap">{t(row.outputKey)}</Td>
                    <Td className="text-ink-secondary">{t(row.noteKey)}</Td>
                  </tr>
                ))}
              </tbody>
            </Table>
          </Section>

          <Section id="upscale" title={t("dev.section.upscale")}>
            <Prose>{t("dev.upscale.body")}</Prose>
            <CodeBlock label={t("dev.upscale.codeLabel")}>{upscaleSample(origin)}</CodeBlock>
            <CodeBlock label={t("dev.upscale.statusLabel")}>{upscaleStatusSample(origin)}</CodeBlock>
            <Table label={t("dev.upscale.limits.aria")}>
              <thead>
                <tr>
                  <Th>{t("dev.upscale.limits.item")}</Th>
                  <Th>{t("dev.upscale.limits.value")}</Th>
                </tr>
              </thead>
              <tbody>
                {upscaleLimitRows.map((row) => (
                  <tr key={row.itemKey}>
                    <Td className="whitespace-nowrap font-medium text-ink-secondary">{t(row.itemKey)}</Td>
                    <Td>{t(row.valueKey)}</Td>
                  </tr>
                ))}
              </tbody>
            </Table>
            <Prose>{t("dev.upscale.queue")}</Prose>
            <Prose>{t("dev.upscale.billing")}</Prose>
          </Section>

          <Section id="quota" title={t("dev.section.quota")}>
            <Prose>{t("dev.quota.body")}</Prose>
            <CodeBlock label={t("dev.quota.codeLabel")}>{quotaHeadersSample}</CodeBlock>
            <Table label={t("dev.errors.aria")}>
              <thead>
                <tr>
                  <Th>HTTP</Th>
                  <Th>code</Th>
                  <Th>{t("dev.errors.meaning")}</Th>
                </tr>
              </thead>
              <tbody>
                {errorRows.map((row) => (
                  <tr key={row.code}>
                    <Td className="font-mono font-semibold tabular-nums">{row.http}</Td>
                    <Td className="font-mono tabular-nums text-ink-secondary">{row.code}</Td>
                    <Td>{t(row.meaningKey)}</Td>
                  </tr>
                ))}
              </tbody>
            </Table>
          </Section>

          <Section id="agents" title={t("dev.section.agents")}>
            <Prose>{t("dev.agents.body")}</Prose>
            <div className="flex flex-wrap gap-3">
              <a
                href="/llms.txt"
                className="inline-flex min-h-control items-center rounded-sm border-thin border-brand-border bg-brand-soft px-3.5 text-ui font-semibold text-brand transition-colors hover:border-brand hover:bg-brand hover:text-surface lg:min-h-control-sm"
              >
                {t("dev.agents.llms")}
              </a>
              <a
                href="/api-doc/openapi.json"
                target="_blank"
                rel="noreferrer"
                className="inline-flex min-h-control items-center gap-1.5 rounded-sm border-thin border-border-strong bg-surface px-3.5 text-ui font-semibold text-ink transition-colors hover:border-brand hover:text-brand lg:min-h-control-sm"
              >
                {t("dev.agents.openapi")}
                <ExternalLinkIcon label={t("dev.external")} className="size-3.5" />
              </a>
            </div>
            <Table label={t("dev.agents.aria")}>
              <thead>
                <tr>
                  <Th>{t("dev.agents.channel")}</Th>
                  <Th>{t("dev.agents.status")}</Th>
                  <Th>{t("dev.agents.note")}</Th>
                </tr>
              </thead>
              <tbody>
                {agentChannelRows.map((row) => (
                  <tr key={row.channelKey}>
                    <Td className="whitespace-nowrap font-mono font-medium">{t(row.channelKey)}</Td>
                    <Td className="whitespace-nowrap">
                      <span className="inline-flex rounded-pill border-thin border-success-border bg-success-soft px-2.5 py-0.5 text-label-sm font-semibold text-success">
                        {t(row.statusKey)}
                      </span>
                    </Td>
                    <Td className="text-ink-secondary">{t(row.noteKey)}</Td>
                  </tr>
                ))}
              </tbody>
            </Table>
          </Section>

          <Section id="cli" title={t("dev.section.cli")}>
            <Prose>{t("dev.cli.body")}</Prose>
            <CodeBlock label={t("dev.cli.installLabel")}>{CLI_INSTALL_COMMAND}</CodeBlock>
            <Prose>{t("dev.cli.platforms")}</Prose>
            <CodeBlock label={t("dev.cli.sampleLabel")}>{t("dev.cli.sample")}</CodeBlock>
            <Table label={t("dev.cli.tableAria")}>
              <tbody>
                {cliRows.map((row) => (
                  <tr key={row.command}>
                    <Td className="whitespace-nowrap font-mono font-medium">{row.command}</Td>
                    <Td className="text-ink-secondary">{t(row.meaningKey)}</Td>
                  </tr>
                ))}
              </tbody>
            </Table>
          </Section>

          <Section id="faq" title={t("dev.faq.title")}>
            <div className="flex flex-col gap-3">
              {developerFaqs.map((faq) => (
                <div
                  key={faq.questionKey}
                  className="flex flex-col gap-2 rounded-md border-thin border-border bg-surface p-5 shadow-xs"
                >
                  <h3 className="text-ui-lg font-bold text-ink">{t(faq.questionKey)}</h3>
                  <p className="text-ui leading-relaxed text-ink-secondary">{t(faq.answerKey)}</p>
                </div>
              ))}
            </div>
          </Section>
        </div>
      </div>
    </Container>
  )
}
