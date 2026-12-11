import type { AnchorHTMLAttributes, ButtonHTMLAttributes, ReactNode } from "react"
import { Link } from "react-router"
import { cx } from "../lib/cx.ts"

export type ButtonVariant = "primary" | "ink" | "outline" | "soft" | "ghost" | "danger"
export type ButtonSize = "xs" | "sm" | "md" | "lg" | "xl" | "responsive"

const variantClass: Record<ButtonVariant, string> = {
  primary: "bg-brand text-surface shadow-primary hover:bg-brand-hover",
  ink: "bg-ink text-surface hover:bg-code-panel",
  outline: "border-thin border-border-strong bg-surface text-ink hover:border-ink hover:bg-surface-subtle",
  soft: "border-thin border-brand-border bg-brand-soft text-brand hover:border-brand hover:bg-brand hover:text-surface",
  ghost: "text-ink-secondary hover:bg-surface-subtle hover:text-ink",
  danger: "bg-danger text-surface hover:bg-danger-hover",
}

const sizeClass: Record<ButtonSize, string> = {
  xs: "h-control-xs px-3 text-label",
  sm: "h-control-sm px-4 text-ui",
  md: "h-control px-4.5 text-ui",
  lg: "h-control-lg px-5 text-body",
  xl: "h-control-xl px-5 text-body",
  responsive: "h-control px-4 text-label md:h-control-sm md:px-4 md:text-ui",
}

const baseClass =
  "inline-flex shrink-0 cursor-pointer items-center justify-center gap-2 whitespace-nowrap rounded-sm font-semibold leading-none transition-colors disabled:pointer-events-none disabled:opacity-disabled"

export const buttonClass = (variant: ButtonVariant, size: ButtonSize, className?: string): string =>
  cx(baseClass, variantClass[variant], sizeClass[size], className)

type StyleProps = {
  variant?: ButtonVariant
  size?: ButtonSize
  className?: string
  children: ReactNode
}

export type ButtonProps = StyleProps & Omit<ButtonHTMLAttributes<HTMLButtonElement>, "className" | "children">

export const Button = ({ variant = "primary", size = "sm", className, children, type = "button", ...rest }: ButtonProps) => (
  <button type={type} className={buttonClass(variant, size, className)} {...rest}>
    {children}
  </button>
)

export type RouteButtonProps = StyleProps & { to: string }

export const LinkButton = ({ variant = "primary", size = "sm", className, children, to }: RouteButtonProps) => (
  <Link to={to} className={buttonClass(variant, size, className)}>
    {children}
  </Link>
)

export type AnchorButtonProps = StyleProps &
  Omit<AnchorHTMLAttributes<HTMLAnchorElement>, "className" | "children" | "href"> & { href: string }

export const AnchorButton = ({ variant = "primary", size = "sm", className, children, href, ...rest }: AnchorButtonProps) => (
  <a href={href} className={buttonClass(variant, size, className)} {...rest}>
    {children}
  </a>
)
