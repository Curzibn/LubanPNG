import type { MessageKey } from "../i18n/messages.ts"

export type PlanCard = {
  id: string
  eyebrowKey: MessageKey
  priceKey: MessageKey
  descriptionKey: MessageKey
  featureKeys: MessageKey[]
}

export const plans: PlanCard[] = [
  {
    id: "free",
    eyebrowKey: "pricing.free.eyebrow",
    priceKey: "pricing.free.price",
    descriptionKey: "pricing.free.description",
    featureKeys: [
      "pricing.free.feature1",
      "pricing.free.feature2",
      "pricing.free.feature3",
      "pricing.free.feature4",
      "pricing.free.feature5",
      "pricing.free.feature6",
    ],
  },
]

export type CountingRule = {
  labelKey: MessageKey
  countKey: MessageKey
  tone: "success" | "neutral" | "feature"
}

export const pricingCountingRules: ReadonlyArray<CountingRule> = [
  { labelKey: "pricing.rules.noGain", countKey: "pricing.rules.noGainCount", tone: "success" },
  { labelKey: "pricing.rules.compress", countKey: "pricing.rules.compressCount", tone: "neutral" },
  { labelKey: "pricing.rules.convert", countKey: "pricing.rules.convertCount", tone: "neutral" },
  { labelKey: "pricing.rules.upscale", countKey: "pricing.rules.upscaleCount", tone: "feature" },
]

export type PricingEntry = {
  key: MessageKey
  to: string
}

export const pricingEntries: PricingEntry[] = [
  { key: "pricing.entry.web", to: "/" },
  { key: "pricing.entry.cli", to: "/developers#cli" },
  { key: "pricing.entry.api", to: "/developers" },
]

export const pricingFaqs = [
  { questionKey: "pricing.faq.q1", answerKey: "pricing.faq.a1" },
  { questionKey: "pricing.faq.q5", answerKey: "pricing.faq.a5" },
  { questionKey: "pricing.faq.q2", answerKey: "pricing.faq.a2" },
  { questionKey: "pricing.faq.q3", answerKey: "pricing.faq.a3" },
  { questionKey: "pricing.faq.q4", answerKey: "pricing.faq.a4" },
] as const satisfies ReadonlyArray<{ questionKey: MessageKey; answerKey: MessageKey }>
