import { execFileSync } from "node:child_process"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { ogLocales, type OgLocaleCopy } from "./og-copy.ts"
import { tokens } from "./tokens.ts"

const packageDir = dirname(fileURLToPath(import.meta.url))
const publicDir = join(packageDir, "..", "..", "apps", "web", "public")
const chrome = process.env.CHROME_BIN ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"

const { color, font, radius, borderWidth, fontWeight, tracking, shadow } = tokens

const canvas = { width: 1200, height: 630 }

const brandMarkSvg = `<svg width="48" height="48" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="og-mark" x1="0" y1="0" x2="32" y2="32" gradientUnits="userSpaceOnUse">
      <stop stop-color="${color.brand}"/>
      <stop offset="1" stop-color="${color["brand-cyan"]}"/>
    </linearGradient>
  </defs>
  <rect width="32" height="32" rx="9" fill="url(#og-mark)"/>
  <rect x="6.5" y="6.5" width="13.5" height="13.5" rx="3.5" stroke="${color.surface}" stroke-width="2" stroke-opacity="0.55"/>
  <rect x="12" y="12" width="13.5" height="13.5" rx="3.5" fill="${color.surface}"/>
  <path d="M16.5 18.75L18.75 21L22.25 16.75" stroke="${color.brand}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
</svg>`

const html = (locale: OgLocaleCopy): string => `<!doctype html>
<html lang="${locale.lang}">
  <head>
    <meta charset="UTF-8" />
    <style>
      * { margin: 0; padding: 0; box-sizing: border-box; }
      body {
        width: ${canvas.width}px;
        height: ${canvas.height}px;
        background-color: ${color.canvas};
        background-image:
          linear-gradient(rgba(37, 99, 235, 0.035) 1px, transparent 1px),
          linear-gradient(90deg, rgba(37, 99, 235, 0.035) 1px, transparent 1px),
          radial-gradient(620px 320px at 86% 18%, rgba(37, 99, 235, 0.14), transparent 72%),
          radial-gradient(420px 240px at 74% 82%, rgba(8, 145, 178, 0.08), transparent 72%);
        background-size: 28px 28px, 28px 28px, auto, auto;
        color: ${color.ink};
        font-family: ${font.body};
        display: flex;
        flex-direction: column;
        justify-content: space-between;
        padding: 58px 72px;
        -webkit-font-smoothing: antialiased;
        overflow: hidden;
      }
      .top {
        display: flex;
        align-items: center;
        justify-content: space-between;
      }
      .brand {
        display: flex;
        align-items: center;
        gap: 16px;
      }
      .wordmark {
        font-family: ${font.display};
        font-weight: ${fontWeight.extrabold};
        font-size: 30px;
        letter-spacing: ${tracking.heading};
        color: ${color.ink};
      }
      .domain {
        font-family: ${font.mono};
        font-size: 20px;
        font-weight: ${fontWeight.medium};
        color: ${color["ink-muted"]};
      }
      .middle {
        display: grid;
        grid-template-columns: 1.25fr 0.85fr;
        gap: 44px;
        align-items: center;
      }
      h1 {
        font-family: ${font.display};
        font-weight: ${fontWeight.extrabold};
        font-size: ${locale.lang === "en" ? "50px" : "56px"};
        line-height: 1.16;
        letter-spacing: ${tracking.hero};
        color: ${color.ink};
      }
      h1 .accent {
        display: block;
        margin-top: 6px;
        background: linear-gradient(95deg, ${color.brand}, ${color["brand-cyan"]});
        -webkit-background-clip: text;
        background-clip: text;
        color: transparent;
      }
      .lede {
        margin-top: 22px;
        font-size: 22px;
        line-height: 1.5;
        color: ${color["ink-secondary"]};
        font-weight: ${fontWeight.medium};
      }
      .sample-card {
        background: ${color.surface};
        border: ${borderWidth.thin} solid ${color.border};
        border-radius: ${radius.xl};
        padding: 28px 30px;
        box-shadow: ${shadow.hero};
        display: flex;
        flex-direction: column;
        gap: 18px;
      }
      .sample-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
      }
      .sample-file {
        font-family: ${font.mono};
        font-size: 18px;
        font-weight: ${fontWeight.semibold};
        color: ${color["ink-secondary"]};
      }
      .sample-metrics {
        display: flex;
        align-items: baseline;
        justify-content: space-between;
        gap: 14px;
      }
      .sample-size {
        font-family: ${font.mono};
        font-size: 22px;
        color: ${color["ink-muted"]};
        font-variant-numeric: tabular-nums;
      }
      .sample-size strong {
        color: ${color.ink};
        font-weight: ${fontWeight.bold};
      }
      .badge-ok {
        font-family: ${font.mono};
        font-size: 20px;
        font-weight: ${fontWeight.bold};
        color: ${color.success};
        background: ${color["success-soft"]};
        border: ${borderWidth.thin} solid ${color["success-border"]};
        border-radius: ${radius.pill};
        padding: 4px 16px;
        font-variant-numeric: tabular-nums;
      }
      .bar-track {
        height: 12px;
        border-radius: ${radius.pill};
        background: ${color.border};
        overflow: hidden;
      }
      .bar-fill {
        width: 23%;
        height: 100%;
        border-radius: ${radius.pill};
        background: ${color["success-fill"]};
      }
      .chips {
        display: flex;
        flex-wrap: wrap;
        gap: 12px;
      }
      .chip {
        font-family: ${font.mono};
        font-size: 18px;
        font-weight: ${fontWeight.semibold};
        border-radius: ${radius.pill};
        padding: 8px 20px;
      }
      .chip-brand {
        color: ${color.brand};
        background: ${color["brand-soft"]};
        border: ${borderWidth.thin} solid ${color["brand-border"]};
      }
      .chip-feature {
        color: ${color.feature};
        background: ${color["feature-soft"]};
        border: ${borderWidth.thin} solid ${color["feature-border"]};
      }
    </style>
  </head>
  <body>
    <div class="top">
      <div class="brand">
        ${brandMarkSvg}
        <span class="wordmark">LubanPNG</span>
      </div>
      <span class="domain">lubanpng.wizthink.cn</span>
    </div>
    <div class="middle">
      <div>
        <h1>
          <span>${locale.headlineLead}</span>
          <span class="accent">${locale.headlineAccent}</span>
        </h1>
        <p class="lede">${locale.lede}</p>
      </div>
      <div class="sample-card">
        <div class="sample-head">
          <span class="sample-file">${locale.sampleFile}</span>
        </div>
        <div class="sample-metrics">
          <span class="sample-size">${locale.sampleBefore} → <strong>${locale.sampleAfter}</strong></span>
          <span class="badge-ok">${locale.sampleSavings}</span>
        </div>
        <div class="bar-track">
          <div class="bar-fill"></div>
        </div>
      </div>
    </div>
    <div class="chips">
      ${locale.chips.map((chip) => `<span class="chip chip-${chip.tone}">${chip.label}</span>`).join("\n      ")}
    </div>
  </body>
</html>
`

const workDir = mkdtempSync(join(tmpdir(), "lubanpng-og-"))
try {
  for (const locale of ogLocales) {
    const page = join(workDir, `${locale.lang}.html`)
    writeFileSync(page, html(locale))
    execFileSync(
      chrome,
      [
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--force-device-scale-factor=1",
        `--window-size=${canvas.width},${canvas.height}`,
        "--virtual-time-budget=4000",
        `--screenshot=${join(publicDir, locale.file)}`,
        `file://${page}`,
      ],
      { stdio: "inherit" },
    )
    process.stdout.write(`og image written to ${join(publicDir, locale.file)}\n`)
  }
} finally {
  rmSync(workDir, { recursive: true, force: true })
}
