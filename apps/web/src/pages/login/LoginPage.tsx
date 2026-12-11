import { useEffect, useState, type FormEvent } from "react"
import { Link, useNavigate, useSearchParams } from "react-router"
import { ErrorCode, errorMessage, isApiError, requestOtp, verifyOtp } from "../../api/client.ts"
import { usePageMeta } from "../../app/usePageMeta.ts"
import { Button } from "../../components/Button.tsx"
import { Container } from "../../components/Container.tsx"
import { CheckIcon } from "../../components/icons.tsx"
import { TextField } from "../../components/TextField.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import { localizedPath } from "../../i18n/locale.ts"
import { cx } from "../../lib/cx.ts"
import { useSession } from "../../session/sessionContext.ts"
import { OTP_LENGTH, OtpInput } from "./OtpInput.tsx"
import { useCountdown } from "./useCountdown.ts"

const DEFAULT_RESEND_SECONDS = 60
const DEFAULT_EXPIRES_SECONDS = 600

const emailPattern = /^[^\s@]+@[^\s@]+\.[^\s@]+$/

const safeNextPath = (raw: string | null): string => {
  if (!raw || !raw.startsWith("/") || raw.startsWith("//")) return "/dashboard"
  return raw
}

type Step = "email" | "code"

const StepIndicator = ({ step }: { step: Step }) => {
  const { t } = useI18n()
  const onCode = step === "code"
  return (
    <ol aria-label={t("login.stepsAria")} className="flex items-center gap-3 text-label font-semibold">
      <li aria-current={!onCode ? "step" : undefined} className="inline-flex items-center gap-2">
        <span
          className={cx(
            "inline-flex size-6 items-center justify-center rounded-pill font-mono text-label-sm font-bold",
            onCode
              ? "border-thin border-success-border bg-success-soft text-success"
              : "bg-brand text-surface",
          )}
        >
          {onCode ? <CheckIcon className="size-3.5" /> : "1"}
        </span>
        <span className={onCode ? "text-ink-secondary" : "text-brand"}>{t("login.step1Label")}</span>
      </li>
      <li aria-hidden="true" className={cx("h-0.5 w-8 rounded-pill", onCode ? "bg-brand" : "bg-border-strong")} />
      <li aria-current={onCode ? "step" : undefined} className="inline-flex items-center gap-2">
        <span
          className={cx(
            "inline-flex size-6 items-center justify-center rounded-pill font-mono text-label-sm font-bold",
            onCode ? "bg-brand text-surface" : "bg-surface-subtle text-ink-muted",
          )}
        >
          2
        </span>
        <span className={onCode ? "text-brand" : "text-ink-muted"}>{t("login.step2Label")}</span>
      </li>
    </ol>
  )
}

export const LoginPage = () => {
  const { locale, t } = useI18n()
  usePageMeta("login")
  const navigate = useNavigate()
  const [searchParams] = useSearchParams()
  const session = useSession()
  const nextPath = localizedPath(safeNextPath(searchParams.get("next")), locale)

  const [step, setStep] = useState<Step>("email")
  const [email, setEmail] = useState("")
  const [emailError, setEmailError] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const [resendAt, setResendAt] = useState<number | null>(null)
  const [expiresMinutes, setExpiresMinutes] = useState(DEFAULT_EXPIRES_SECONDS / 60)
  const [code, setCode] = useState("")
  const [codeError, setCodeError] = useState<string | null>(null)
  const [verifying, setVerifying] = useState(false)
  const resendSeconds = useCountdown(resendAt)

  useEffect(() => {
    if (session.status === "ready" && session.signedIn) navigate(nextPath, { replace: true })
  }, [session.status, session.signedIn, navigate, nextPath])

  const otpErrorMessage = (error: unknown): string => {
    if (isApiError(error) && (error.status === 503 || error.code === ErrorCode.serviceUnconfigured)) {
      return t("login.error.mailUnavailable")
    }
    return errorMessage(error, t("login.error.sendFailed"))
  }

  const sendCode = async () => {
    const trimmed = email.trim()
    if (!emailPattern.test(trimmed)) {
      setEmailError(t("login.error.invalidEmail"))
      return
    }
    setEmailError(null)
    setSending(true)
    try {
      const result = await requestOtp(trimmed)
      setEmail(trimmed)
      setResendAt(Date.now() + (result.resend_after || DEFAULT_RESEND_SECONDS) * 1000)
      setExpiresMinutes(Math.max(1, Math.round((result.expires_in || DEFAULT_EXPIRES_SECONDS) / 60)))
      setCode("")
      setCodeError(null)
      setStep("code")
    } catch (error) {
      const message = otpErrorMessage(error)
      if (step === "code") setCodeError(message)
      else setEmailError(message)
    } finally {
      setSending(false)
    }
  }

  const handleEmailSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    void sendCode()
  }

  const verify = async (candidate: string) => {
    if (candidate.length !== OTP_LENGTH || verifying) return
    setVerifying(true)
    setCodeError(null)
    try {
      await verifyOtp(email, candidate)
      await session.refresh()
      navigate(nextPath, { replace: true })
    } catch (error) {
      setCodeError(errorMessage(error, t("login.error.verifyFailed")))
      setCode("")
    } finally {
      setVerifying(false)
    }
  }

  const handleCodeSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    if (code.length !== OTP_LENGTH) {
      setCodeError(t("login.error.codeLength", { count: OTP_LENGTH }))
      return
    }
    void verify(code)
  }

  return (
    <div className="flex flex-1 flex-col justify-center bg-hero-glow">
      <Container className="py-10 md:py-16">
        <div className="mx-auto flex w-full max-w-card flex-col items-center gap-6">
          <StepIndicator step={step} />

          <section className="flex w-full flex-col gap-6 rounded-lg border-thin border-border bg-surface p-6 shadow-hero md:p-8">
            {step === "email" ? (
              <>
                <div className="flex flex-col gap-1.5">
                  <h1 className="font-display text-heading-lg font-extrabold tracking-heading text-ink">
                    {t("login.title.email")}
                  </h1>
                  <p className="text-ui leading-relaxed text-ink-secondary">{t("login.desc.email")}</p>
                </div>
                <form onSubmit={handleEmailSubmit} noValidate className="flex flex-col gap-5">
                  <TextField
                    id="login-email"
                    label={t("login.email")}
                    type="email"
                    name="email"
                    autoComplete="email"
                    inputMode="email"
                    placeholder="name@example.com"
                    value={email}
                    disabled={sending}
                    error={emailError}
                    onChange={(event) => setEmail(event.target.value)}
                    required
                  />
                  <Button type="submit" variant="primary" size="lg" disabled={sending} className="w-full">
                    {sending ? t("login.sending") : t("login.send")}
                  </Button>
                  <p className="text-label-sm leading-relaxed text-ink-muted">
                    {t("login.terms.prefix")}{" "}
                    <Link to={localizedPath("/terms", locale)} className="font-medium text-brand hover:text-brand-hover">
                      {t("login.terms.link")}
                    </Link>{" "}
                    {t("login.terms.and")}{" "}
                    <Link to={localizedPath("/privacy", locale)} className="font-medium text-brand hover:text-brand-hover">
                      {t("login.terms.privacy")}
                    </Link>
                    {t("login.terms.suffix")}
                  </p>
                </form>
                <p className="border-t-thin border-border-subtle pt-4 text-label-sm text-ink-muted">
                  {t("login.benefits")}
                </p>
              </>
            ) : (
              <>
                <div className="flex flex-col gap-1.5">
                  <h1 className="font-display text-heading-lg font-extrabold tracking-heading text-ink">
                    {t("login.code.title")}
                  </h1>
                  <p className="text-ui leading-relaxed text-ink-secondary">
                    {t("login.code.sentPrefix")}{" "}
                    <span className="font-mono font-semibold text-ink">{email}</span>
                    {t("login.code.sentSuffix", { minutes: expiresMinutes })}
                  </p>
                </div>
                <form onSubmit={handleCodeSubmit} className="flex flex-col gap-5">
                  <OtpInput
                    value={code}
                    onChange={(next) => {
                      setCode(next)
                      if (codeError) setCodeError(null)
                    }}
                    onComplete={(complete) => void verify(complete)}
                    disabled={verifying}
                    autoFocus
                  />
                  {codeError && (
                    <p role="alert" className="text-label font-medium text-danger">
                      {codeError}
                    </p>
                  )}
                  <Button type="submit" variant="primary" size="lg" disabled={verifying} className="w-full">
                    {verifying ? t("login.verifying") : t("login.verify")}
                  </Button>
                  <div className="flex flex-wrap items-center justify-between gap-2 text-label text-ink-secondary">
                    <span className="inline-flex min-h-control items-center tabular-nums md:min-h-0">
                      {t("login.noCode")}
                      <button
                        type="button"
                        onClick={() => void sendCode()}
                        disabled={sending || resendSeconds > 0}
                        className="cursor-pointer font-semibold text-brand transition-colors hover:text-brand-hover disabled:cursor-default disabled:font-normal disabled:text-ink-muted"
                      >
                        {t("login.resend")}
                      </button>
                      {resendSeconds > 0 && t("login.resendIn", { seconds: resendSeconds })}
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        setStep("email")
                        setCode("")
                        setCodeError(null)
                      }}
                      className="inline-flex min-h-control cursor-pointer items-center font-semibold text-brand transition-colors hover:text-brand-hover md:min-h-0"
                    >
                      {t("login.changeEmail")}
                    </button>
                  </div>
                </form>
              </>
            )}
          </section>

          <p className="text-center text-label-sm leading-relaxed text-ink-muted">{t("login.limitNote")}</p>
        </div>
      </Container>
    </div>
  )
}
