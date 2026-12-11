import { useEffect, useRef, useState, type DragEvent, type ReactNode } from "react"
import { Button } from "../../components/Button.tsx"
import { UploadTrayIcon } from "../../components/icons.tsx"
import { useI18n } from "../../i18n/I18nProvider.tsx"
import { cx } from "../../lib/cx.ts"
import { formatBytes } from "../../lib/format.ts"
import { ACCEPTED_MIME_TYPES, MAX_BATCH_FILES } from "./compressorRules.ts"

const preventBrowserFileDrop = (event: Event) => event.preventDefault()

export const Dropzone = ({
  onFiles,
  maxFileSize,
  children,
}: {
  onFiles: (files: File[]) => void
  maxFileSize: number | null
  children?: ReactNode
}) => {
  const { t } = useI18n()
  const inputRef = useRef<HTMLInputElement>(null)
  const dragDepth = useRef(0)
  const [dragging, setDragging] = useState(false)

  useEffect(() => {
    window.addEventListener("dragover", preventBrowserFileDrop)
    window.addEventListener("drop", preventBrowserFileDrop)
    return () => {
      window.removeEventListener("dragover", preventBrowserFileDrop)
      window.removeEventListener("drop", preventBrowserFileDrop)
    }
  }, [])

  const openPicker = () => inputRef.current?.click()

  const handleDragEnter = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault()
    dragDepth.current += 1
    setDragging(true)
  }

  const handleDragLeave = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault()
    dragDepth.current = Math.max(0, dragDepth.current - 1)
    if (dragDepth.current === 0) setDragging(false)
  }

  const handleDrop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault()
    dragDepth.current = 0
    setDragging(false)
    const files = Array.from(event.dataTransfer.files)
    if (files.length > 0) onFiles(files)
  }

  const sizeHint = maxFileSize === null ? "" : t("dropzone.sizeHint", { size: formatBytes(maxFileSize, { trim: true }) })

  return (
    <div
      onDragEnter={handleDragEnter}
      onDragOver={(event) => event.preventDefault()}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
      onClick={(event) => {
        const target = event.target as HTMLElement
        if (target.closest("a, button, input")) return
        openPicker()
      }}
      className={cx(
        "flex cursor-pointer flex-col items-center gap-3 rounded-md border-frame border-dashed px-4 py-6 text-center transition-colors md:gap-3.5 md:px-10 md:py-9",
        dragging ? "border-brand bg-optics-grid-active" : "border-drop-idle bg-optics-grid hover:border-brand",
      )}
    >
      <div className="flex size-11 items-center justify-center rounded-md bg-brand-gradient text-surface shadow-orb md:size-12">
        <UploadTrayIcon label={t("dropzone.icon")} className="size-5 md:size-6" />
      </div>
      <button
        type="button"
        onClick={openPicker}
        className="cursor-pointer font-display text-ui-lg font-bold tracking-tight text-ink md:text-heading"
      >
        <span className="md:hidden">{t("dropzone.pick.mobile")}</span>
        <span className="hidden md:inline">{dragging ? t("dropzone.pick.dragging") : t("dropzone.pick.desktop")}</span>
      </button>
      <p className="text-label text-ink-secondary">
        <span className="md:hidden">
          {t("dropzone.limit.mobile", { count: MAX_BATCH_FILES })}
          {sizeHint}
        </span>
        <span className="hidden md:inline">
          {t("dropzone.limit.desktop", { count: MAX_BATCH_FILES, sizeHint })}
        </span>
      </p>
      <Button variant="primary" size="lg" onClick={openPicker} className="mt-1 w-full md:hidden">
        {t("dropzone.choose")}
      </Button>
      {children}
      <input
        ref={inputRef}
        type="file"
        multiple
        hidden
        accept={ACCEPTED_MIME_TYPES.join(",")}
        aria-label={t("dropzone.inputLabel")}
        onChange={(event) => {
          const files = Array.from(event.target.files ?? [])
          event.target.value = ""
          if (files.length > 0) onFiles(files)
        }}
      />
    </div>
  )
}
