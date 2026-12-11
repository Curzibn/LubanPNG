import { renderToStaticMarkup } from "react-dom/server"
import { MemoryRouter } from "react-router"
import { describe, expect, it } from "vitest"
import { I18nProvider } from "../../i18n/I18nProvider.tsx"
import { SessionContext, type SessionValue } from "../../session/sessionContext.ts"
import { LoginPage } from "./LoginPage.tsx"

const guestSession: SessionValue = {
  status: "ready",
  me: null,
  signedIn: false,
  refresh: async () => undefined,
  applyQuota: () => undefined,
  signOut: async () => undefined,
}

const renderLogin = (path: string): string =>
  renderToStaticMarkup(
    <MemoryRouter initialEntries={[path]}>
      <I18nProvider>
        <SessionContext value={guestSession}>
          <LoginPage />
        </SessionContext>
      </I18nProvider>
    </MemoryRouter>,
  )

describe("LoginPage", () => {
  it("renders a single-card first step with progress indicator and hides the OTP inputs until step 2", () => {
    const html = renderLogin("/login")
    expect(html).toContain("输入邮箱")
    expect(html).toContain("填写验证码")
    expect(html).toContain("发送验证码")
    expect(html).toContain("首次登录自动建号")
    expect(html).not.toContain("one-time-code")
  })

  it("renders the English single-card flow on /en/login", () => {
    const html = renderLogin("/en/login")
    expect(html).toContain("Enter email")
    expect(html).toContain("Enter code")
    expect(html).toContain("Send code")
    expect(html).not.toContain("one-time-code")
  })
})
