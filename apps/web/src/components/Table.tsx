import type { ReactNode, TdHTMLAttributes, ThHTMLAttributes } from "react"
import { cx } from "../lib/cx.ts"

export const Table = ({ children, className, label }: { children: ReactNode; className?: string; label?: string }) => (
  <div className="relative w-full overflow-hidden rounded-md border-thin border-border bg-surface shadow-xs">
    <div className="relative w-full overflow-x-auto">
      <table aria-label={label} className={cx("w-full border-collapse text-ui", className)}>
        {children}
      </table>
    </div>
  </div>
)

type ThProps = ThHTMLAttributes<HTMLTableCellElement> & { children?: ReactNode }

export const Th = ({ children, className, ...rest }: ThProps) => (
  <th
    scope="col"
    className={cx(
      "relative whitespace-nowrap border-b-thin border-border bg-surface-muted px-4 py-3 text-left font-mono text-label-sm font-semibold text-ink-muted",
      className,
    )}
    {...rest}
  >
    {children}
  </th>
)

type TdProps = TdHTMLAttributes<HTMLTableCellElement> & { children?: ReactNode }

export const Td = ({ children, className, ...rest }: TdProps) => (
  <td className={cx("border-b-thin border-border-subtle px-4 py-3 align-top leading-normal text-ink", className)} {...rest}>
    {children}
  </td>
)
