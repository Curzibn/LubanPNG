import { useEffect, useState } from "react"
import { Link } from "react-router"
import { Container } from "../../components/Container.tsx"
import { ArrowRightIcon, CheckIcon, CopyIcon } from "../../components/icons.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import { localizedPath } from "../../i18n/locale.ts"
import { CLI_INSTALL_COMMAND } from "../../lib/cliRelease.ts"
import { cx } from "../../lib/cx.ts"

type IntegrationTab = "rest" | "cli" | "mcp"

const restSample = (origin: string): string =>
  [
    `curl -X POST ${origin}/v1/images/compress \\`,
    '  -H "Authorization: Bearer lp_live_…" \\',
    '  -F "file=@photo.png"',
    "",
    '{ "code": 0, "data": { "task_id": "550e…" } }',
  ].join("\n")

const mcpSample = (origin: string): string =>
  [
    "{",
    '  "mcpServers": {',
    '    "lubanpng": {',
    '      "type": "http",',
    `      "url": "${origin}/mcp"`,
    "    }",
    "  }",
    "}",
  ].join("\n")

const tabs: ReadonlyArray<{ id: IntegrationTab; labelKey: "teaser.tab.rest" | "teaser.tab.cli" | "teaser.tab.mcp" }> = [
  { id: "rest", labelKey: "teaser.tab.rest" },
  { id: "cli", labelKey: "teaser.tab.cli" },
  { id: "mcp", labelKey: "teaser.tab.mcp" },
]

export const IntegrationTeaser = () => {
  const { locale, t } = useI18n()
  const origin = window.location.origin
  const [activeTab, setActiveTab] = useState<IntegrationTab>("rest")
  const [copied, setCopied] = useState(false)

  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), 2000)
    return () => clearTimeout(timer)
  }, [copied])

  useEffect(() => {
    setCopied(false)
  }, [activeTab])

  const tabMeta = {
    rest: {
      title: t("teaser.api.title"),
      codeLabel: t("teaser.api.curlLabel"),
      code: restSample(origin),
      note: t("teaser.api.note"),
      linkLabel: t("teaser.api.docs"),
      to: localizedPath("/developers", locale),
    },
    cli: {
      title: t("teaser.cli.title"),
      codeLabel: t("teaser.cli.sampleLabel"),
      code: `$ ${CLI_INSTALL_COMMAND}\n${t("teaser.cli.sample")}`,
      note: t("dev.cli.platforms"),
      linkLabel: t("teaser.cli.docs"),
      to: `${localizedPath("/developers", locale)}#cli`,
    },
    mcp: {
      title: t("teaser.mcp.title"),
      codeLabel: t("teaser.mcp.codeLabel"),
      code: mcpSample(origin),
      note: t("teaser.mcp.note"),
      linkLabel: t("teaser.mcp.docs"),
      to: `${localizedPath("/developers", locale)}#agents`,
    },
  }[activeTab]

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(tabMeta.code)
      setCopied(true)
    } catch {
      setCopied(false)
    }
  }

  return (
    <Container className="pt-8 md:pt-12">
      <div className="mx-auto grid w-full max-w-board grid-cols-1 gap-4 lg:grid-home-ext lg:gap-5">
        <section
          aria-labelledby="integration-teaser-heading"
          className="flex flex-col overflow-hidden rounded-lg border-thin border-code-border bg-code-bg text-code-text shadow-card"
        >
          <div className="flex flex-wrap items-center justify-between gap-2 border-b-thin border-code-border bg-code-panel px-3.5 py-2.5 md:px-4">
            <div role="tablist" aria-label={t("teaser.tabsAria")} className="flex items-center gap-1">
              {tabs.map((tab) => {
                const selected = tab.id === activeTab
                return (
                  <button
                    key={tab.id}
                    type="button"
                    role="tab"
                    id={`teaser-tab-${tab.id}`}
                    aria-selected={selected}
                    aria-controls="teaser-tabpanel"
                    onClick={() => setActiveTab(tab.id)}
                    className={cx(
                      "inline-flex min-h-control cursor-pointer items-center rounded-xs px-3 font-mono text-label-sm font-semibold transition-colors sm:min-h-control-xs",
                      selected ? "bg-brand text-surface" : "text-code-muted hover:text-code-text",
                    )}
                  >
                    {t(tab.labelKey)}
                  </button>
                )
              })}
            </div>
            <button
              type="button"
              onClick={handleCopy}
              className="inline-flex min-h-control shrink-0 cursor-pointer items-center gap-1.5 rounded-xs border-thin border-code-border bg-code-action px-2.5 text-label-sm font-medium text-code-text transition-colors hover:bg-code-action-hover sm:min-h-control-xs"
            >
              {copied ? <CheckIcon className="size-3.5" /> : <CopyIcon className="size-3.5" />}
              {copied ? t("code.copied") : t("code.copy")}
            </button>
          </div>
          <div
            id="teaser-tabpanel"
            role="tabpanel"
            aria-labelledby={`teaser-tab-${activeTab}`}
            className="flex flex-1 flex-col gap-3.5 p-4 md:p-5"
          >
            <h2 id="integration-teaser-heading" className="font-display text-ui-lg font-bold tracking-tight text-surface">
              {tabMeta.title}
            </h2>
            <pre
              aria-label={tabMeta.codeLabel}
              className="overflow-x-auto whitespace-pre rounded-sm border-thin border-code-border bg-code-panel px-3.5 py-3 font-mono text-code text-code-text"
            >
              <code>{tabMeta.code}</code>
            </pre>
            <div className="mt-auto flex flex-col gap-2 pt-1 text-label sm:flex-row sm:items-center sm:justify-between">
              <p className="text-code-muted">{tabMeta.note}</p>
              <Link
                to={tabMeta.to}
                className="inline-flex min-h-control shrink-0 items-center gap-1 font-semibold text-code-accent transition-colors hover:text-surface sm:min-h-0"
              >
                {tabMeta.linkLabel}
                <ArrowRightIcon className="size-3.5" />
              </Link>
            </div>
          </div>
        </section>

        <section
          aria-labelledby="upscale-teaser-heading"
          className="flex flex-col justify-between gap-5 rounded-lg border-thin border-feature-border bg-feature-gradient p-5 shadow-card md:p-6"
        >
          <div className="flex flex-col gap-2.5">
            <span className="inline-flex w-fit rounded-pill border-thin border-feature-border bg-feature-soft px-2.5 py-1 text-micro font-bold text-feature">
              {t("teaser.upscale.badge")}
            </span>
            <h2 id="upscale-teaser-heading" className="font-display text-heading-sm font-bold tracking-tight text-ink md:text-heading">
              {t("teaser.upscale.title")}
            </h2>
            <p className="text-ui leading-relaxed text-ink-secondary">{t("teaser.upscale.body")}</p>
          </div>
          <Link
            to={`${localizedPath("/developers", locale)}#upscale`}
            className="group flex min-h-control flex-col gap-1.5 rounded-md border-thin border-feature-border bg-surface px-4 py-3 shadow-xs transition-colors hover:border-feature"
          >
            <span className="font-mono text-label font-bold text-ink-secondary">
              {t("teaser.upscale.from")} <span className="text-ink-muted">→</span>{" "}
              <span className="text-feature">{t("teaser.upscale.to")}</span>
            </span>
            <span className="inline-flex items-center gap-1 text-label font-semibold text-feature transition-colors group-hover:text-feature-hover">
              {t("teaser.upscale.link")}
              <ArrowRightIcon className="size-3.5" />
            </span>
          </Link>
        </section>
      </div>
    </Container>
  )
}
