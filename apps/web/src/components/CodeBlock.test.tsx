import { renderToStaticMarkup } from "react-dom/server"
import { MemoryRouter } from "react-router"
import { describe, expect, it } from "vitest"
import { I18nProvider } from "../i18n/I18nProvider.tsx"
import { CodeBlock } from "./CodeBlock.tsx"

const renderCode = (path: string, label: string, body: string): string =>
  renderToStaticMarkup(
    <MemoryRouter initialEntries={[path]}>
      <I18nProvider>
        <CodeBlock label={label}>{body}</CodeBlock>
      </I18nProvider>
    </MemoryRouter>,
  )

describe("CodeBlock", () => {
  it("places the copy button in a dedicated header bar before the preformatted code block", () => {
    const html = renderCode("/developers", "Upload example", "curl -X POST https://lubanpng.wizthink.cn/v1/images/compress")
    expect(html).toContain("Upload example")
    expect(html).toContain("复制")
    expect(html).not.toContain("absolute")
    expect(html.indexOf("复制")).toBeLessThan(html.indexOf("<pre"))
  })

  it("renders English copy label on /en routes", () => {
    const html = renderCode("/en/developers", "Upload example", "curl https://lubanpng.wizthink.cn")
    expect(html).toContain("Copy")
    expect(html.indexOf("Copy")).toBeLessThan(html.indexOf("<pre"))
  })
})
