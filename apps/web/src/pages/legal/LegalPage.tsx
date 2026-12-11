import { usePageMeta } from "../../app/usePageMeta.ts"
import { Container } from "../../components/Container.tsx"
import { Eyebrow } from "../../components/Eyebrow.tsx"
import type { RouteMetaId } from "../../i18n/meta.ts"

export const LegalPage = ({
  metaId,
  eyebrow,
  title,
  paragraphs,
}: {
  metaId: RouteMetaId
  eyebrow: string
  title: string
  paragraphs: string[]
}) => {
  usePageMeta(metaId)
  return (
    <Container className="pt-8 md:pt-14">
      <article className="mx-auto flex w-full max-w-prose flex-col gap-6 rounded-lg border-thin border-border bg-surface p-6 shadow-card md:p-10">
        <header className="flex flex-col gap-2.5 border-b-thin border-border-subtle pb-5">
          <Eyebrow tone="brand" size="sm">
            {eyebrow}
          </Eyebrow>
          <h1 className="font-display text-page-mobile font-extrabold tracking-heading text-ink md:text-page">
            {title}
          </h1>
        </header>
        <ol className="flex flex-col gap-5 text-body leading-relaxed text-ink-secondary">
          {paragraphs.map((paragraph, index) => (
            <li key={paragraph} className="flex gap-4">
              <span className="w-6 shrink-0 pt-0.5 font-mono text-label font-bold tabular-nums text-brand">
                {String(index + 1).padStart(2, "0")}
              </span>
              <p className="text-ink">{paragraph}</p>
            </li>
          ))}
        </ol>
      </article>
    </Container>
  )
}
