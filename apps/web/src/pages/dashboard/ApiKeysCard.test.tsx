import { renderToStaticMarkup } from "react-dom/server"
import { MemoryRouter } from "react-router"
import { describe, expect, it } from "vitest"
import type { ApiKey } from "../../api/client.ts"
import { I18nProvider } from "../../i18n/I18nProvider.tsx"
import { ApiKeyMobileCard } from "./ApiKeysCard.tsx"

const apiKey = (overrides: Partial<ApiKey> = {}): ApiKey => ({
  id: "key-1",
  name: "MacBook CLI",
  prefix: "lp_live_9f2a",
  suffix: "8c1d",
  created_at: "2026-12-06T08:00:00Z",
  last_used_at: null,
  ...overrides,
})

const renderCard = (key: ApiKey, path = "/dashboard", revoking = false): string =>
  renderToStaticMarkup(
    <MemoryRouter initialEntries={[path]}>
      <I18nProvider>
        <ul>
          <ApiKeyMobileCard apiKey={key} revoking={revoking} onRevoke={() => {}} />
        </ul>
      </I18nProvider>
    </MemoryRouter>,
  )

describe("ApiKeyMobileCard", () => {
  it("renders key name, masked token, timestamps and a touch-sized revoke button in Chinese", () => {
    const html = renderCard(apiKey())
    expect(html).toContain("MacBook CLI")
    expect(html).toContain("lp_live_9f2a…8c1d")
    expect(html).toContain("创建")
    expect(html).toContain("最近使用")
    expect(html).toContain("从未")
    expect(html).toContain("吊销")
    expect(html).toContain("min-h-control")
  })

  it("renders localized labels and revoking state in English", () => {
    const html = renderCard(apiKey(), "/en/dashboard", true)
    expect(html).toContain("MacBook CLI")
    expect(html).toContain("Created")
    expect(html).toContain("Last used")
    expect(html).toContain("Never")
    expect(html).toContain("Revoking…")
  })
})
