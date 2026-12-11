export type OgChip = {
  label: string
  tone: "brand" | "feature"
}

export type OgLocaleCopy = {
  file: string
  lang: string
  headlineLead: string
  headlineAccent: string
  lede: string
  sampleFile: string
  sampleBefore: string
  sampleAfter: string
  sampleSavings: string
  chips: OgChip[]
}

export const ogLocales: OgLocaleCopy[] = [
  {
    file: "og.png",
    lang: "zh-CN",
    headlineLead: "在线压缩图片，",
    headlineAccent: "留住清晰画质",
    lede: "免费使用 · 没变小不计次 · 动图保留动画",
    sampleFile: "hero-banner.png → WEBP",
    sampleBefore: "2.1 MB",
    sampleAfter: "482 KB",
    sampleSavings: "-77%",
    chips: [
      { label: "网页", tone: "brand" },
      { label: "REST API", tone: "brand" },
      { label: "CLI", tone: "brand" },
      { label: "MCP", tone: "brand" },
      { label: "2× · 4× 放大", tone: "feature" },
    ],
  },
  {
    file: "og-en.png",
    lang: "en",
    headlineLead: "Compress images cleanly,",
    headlineAccent: "keep them sharp",
    lede: "Free to use · No gain, no charge · Animations stay intact",
    sampleFile: "hero-banner.png → WEBP",
    sampleBefore: "2.1 MB",
    sampleAfter: "482 KB",
    sampleSavings: "-77%",
    chips: [
      { label: "Web", tone: "brand" },
      { label: "REST API", tone: "brand" },
      { label: "CLI", tone: "brand" },
      { label: "MCP", tone: "brand" },
      { label: "2× · 4× Upscale", tone: "feature" },
    ],
  },
]
