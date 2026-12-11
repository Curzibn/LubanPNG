import { useEffect, useState } from "react"
import { Link, useLocation, useNavigate } from "react-router"
import { useI18n } from "../i18n/I18nProvider.tsx"
import { localizedPath, stripLocalePrefix } from "../i18n/locale.ts"
import { cx } from "../lib/cx.ts"
import { useSession } from "../session/sessionContext.ts"
import { BrandLink } from "./BrandMark.tsx"
import { LinkButton } from "./Button.tsx"
import { CloseIcon, MenuIcon } from "./icons.tsx"
import { LanguageSwitcher } from "./LanguageSwitcher.tsx"

const navItems = [
  { labelKey: "header.nav.pricing", to: "/pricing" },
  { labelKey: "header.nav.developers", to: "/developers" },
  { labelKey: "header.nav.cli", to: "/developers#cli" },
] as const

const isNavItemActive = (itemTo: string, pathname: string, hash: string): boolean => {
  const cleanPath = stripLocalePrefix(pathname)
  if (itemTo === "/developers#cli") return cleanPath === "/developers" && hash === "#cli"
  if (itemTo === "/developers") return cleanPath === "/developers" && hash !== "#cli"
  return cleanPath === itemTo
}

const mobileLinkClass = "flex min-h-control items-center px-4 text-body font-medium transition-colors"

const initialOf = (email: string): string => email.trim().charAt(0).toUpperCase() || "?"

const AccountChip = ({ email }: { email: string }) => {
  const { locale } = useI18n()
  return (
    <Link
      to={localizedPath("/dashboard", locale)}
      className="flex items-center gap-2 rounded-pill border-thin border-border bg-surface py-1.5 pl-1.5 pr-3 text-ui font-medium text-ink transition-colors hover:border-brand"
    >
      <span className="flex size-6 shrink-0 items-center justify-center rounded-pill border-thin border-brand-border bg-brand-soft text-label-sm font-bold text-brand">
        {initialOf(email)}
      </span>
      <span className="max-w-44 truncate">{email}</span>
    </Link>
  )
}

export const SiteHeader = () => {
  const { locale, t } = useI18n()
  const { me, signedIn, signOut } = useSession()
  const location = useLocation()
  const navigate = useNavigate()
  const [menuOpen, setMenuOpen] = useState(false)
  const [signingOut, setSigningOut] = useState(false)
  const onLoginPage = stripLocalePrefix(location.pathname) === "/login"

  useEffect(() => {
    setMenuOpen(false)
  }, [location.pathname, location.hash])

  const handleSignOut = async () => {
    setSigningOut(true)
    try {
      await signOut()
      navigate(localizedPath("/", locale))
    } finally {
      setSigningOut(false)
    }
  }

  const authSlot = signedIn && me?.email ? (
    <div className="flex items-center gap-3">
      <AccountChip email={me.email} />
      <button
        type="button"
        onClick={handleSignOut}
        disabled={signingOut}
        className="cursor-pointer text-ui font-medium text-ink-secondary transition-colors hover:text-brand disabled:opacity-disabled"
      >
        {t("header.signOut")}
      </button>
    </div>
  ) : onLoginPage ? null : (
    <LinkButton to={localizedPath("/login", locale)} variant="outline" size="sm">
      {t("header.signIn")}
    </LinkButton>
  )

  return (
    <header className="sticky top-0 z-header border-b-thin border-border bg-header-glass">
      <div className="px-4 md:px-10">
        <div className="mx-auto flex h-14 w-full max-w-page items-center justify-between gap-4 md:h-16">
          <BrandLink />
          <nav aria-label={t("header.nav.aria")} className="hidden items-center gap-7 text-ui md:flex">
            {navItems.map((item) => {
              const active = isNavItemActive(item.to, location.pathname, location.hash)
              return (
                <Link
                  key={item.to}
                  to={localizedPath(item.to, locale)}
                  aria-current={active ? "page" : undefined}
                  className={cx(
                    "transition-colors hover:text-brand",
                    active ? "font-semibold text-brand" : "font-medium text-ink-secondary",
                  )}
                >
                  {t(item.labelKey)}
                </Link>
              )
            })}
            <div className="flex items-center gap-3 pl-2">
              <LanguageSwitcher />
              {authSlot}
            </div>
          </nav>
          <button
            type="button"
            aria-label={menuOpen ? t("header.menu.close") : t("header.menu.open")}
            aria-expanded={menuOpen}
            aria-controls="mobile-menu"
            onClick={() => setMenuOpen((open) => !open)}
            className="-mr-2 flex size-11 cursor-pointer items-center justify-center rounded-sm text-ink-secondary transition-colors hover:bg-surface-subtle hover:text-ink md:hidden"
          >
            {menuOpen ? <CloseIcon className="size-6" /> : <MenuIcon className="size-6" />}
          </button>
        </div>
      </div>
      {menuOpen && (
        <nav
          id="mobile-menu"
          aria-label={t("header.nav.aria")}
          className="absolute inset-x-0 top-full z-menu flex flex-col border-b-thin border-border bg-surface py-2 shadow-menu md:hidden"
        >
          {navItems.map((item) => {
            const active = isNavItemActive(item.to, location.pathname, location.hash)
            return (
              <Link
                key={item.to}
                to={localizedPath(item.to, locale)}
                aria-current={active ? "page" : undefined}
                className={cx(mobileLinkClass, active ? "bg-brand-soft font-semibold text-brand" : "text-ink")}
              >
                {t(item.labelKey)}
              </Link>
            )
          })}
          <div className="px-4 py-2">
            <LanguageSwitcher />
          </div>
          {signedIn && me?.email ? (
            <>
              <Link to={localizedPath("/dashboard", locale)} className={cx(mobileLinkClass, "text-ink")}>
                {t("header.dashboardWithEmail", { email: me.email })}
              </Link>
              <button
                type="button"
                onClick={handleSignOut}
                disabled={signingOut}
                className={cx(mobileLinkClass, "cursor-pointer text-left text-ink-secondary")}
              >
                {t("header.signOut")}
              </button>
            </>
          ) : (
            <Link to={localizedPath("/login", locale)} className={cx(mobileLinkClass, "font-semibold text-brand")}>
              {t("header.signIn")}
            </Link>
          )}
        </nav>
      )}
    </header>
  )
}
