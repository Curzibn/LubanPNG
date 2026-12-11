import { tokens } from "./tokens.ts"

type Declarations = Record<string, string>

const declarationLines = (prefix: string, values: Declarations): string[] =>
  Object.entries(values).map(([name, value]) => `  --${prefix}-${name}: ${value};`)

const textLines = (): string[] =>
  Object.entries(tokens.text).flatMap(([name, step]) => [
    `  --text-${name}: ${step.size};`,
    `  --text-${name}--line-height: ${step.lineHeight};`,
  ])

const borderSides: Record<string, string> = {
  "": "border-width",
  "t-": "border-top-width",
  "b-": "border-bottom-width",
  "l-": "border-left-width",
  "r-": "border-right-width",
}

const borderUtilities = (): string[] =>
  Object.keys(tokens.borderWidth).flatMap((name) =>
    Object.entries(borderSides).map(
      ([side, property]) => `@utility border-${side}${name} {\n  ${property}: var(--border-width-${name});\n}`,
    ),
  )

const singleValueUtilities = (
  utilityPrefix: string,
  variablePrefix: string,
  property: string,
  values: Declarations,
): string[] =>
  Object.keys(values).map(
    (name) => `@utility ${utilityPrefix}-${name} {\n  ${property}: var(--${variablePrefix}-${name});\n}`,
  )

const surfaceUtilities = (): string[] => [
  `@utility bg-header-glass {\n  background-color: rgb(255 255 255 / 0.88);\n  backdrop-filter: blur(12px);\n  -webkit-backdrop-filter: blur(12px);\n}`,
  `@utility bg-hero-glow {\n  background-image:\n    radial-gradient(640px 240px at 50% 0%, rgb(37 99 235 / 0.085), transparent 72%),\n    radial-gradient(380px 180px at 78% 12%, rgb(8 145 178 / 0.055), transparent 70%);\n}`,
  `@utility bg-optics-grid {\n  background-color: var(--color-surface-tint);\n  background-image:\n    linear-gradient(rgb(37 99 235 / 0.03) 1px, transparent 1px),\n    linear-gradient(90deg, rgb(37 99 235 / 0.03) 1px, transparent 1px);\n  background-size: 22px 22px;\n}`,
  `@utility bg-optics-grid-active {\n  background-color: var(--color-brand-soft);\n  background-image:\n    linear-gradient(rgb(37 99 235 / 0.06) 1px, transparent 1px),\n    linear-gradient(90deg, rgb(37 99 235 / 0.06) 1px, transparent 1px);\n  background-size: 22px 22px;\n}`,
  `@utility bg-brand-gradient {\n  background-image: linear-gradient(135deg, var(--color-brand), var(--color-brand-cyan));\n}`,
  `@utility text-brand-gradient {\n  background-image: linear-gradient(95deg, var(--color-brand), var(--color-brand-cyan));\n  -webkit-background-clip: text;\n  background-clip: text;\n  color: transparent;\n}`,
  `@utility bg-feature-gradient {\n  background-image: linear-gradient(155deg, var(--color-surface) 0%, var(--color-feature-soft) 100%);\n}`,
  `@utility border-drop-idle {\n  border-color: rgb(37 99 235 / 0.36);\n}`,
  `@utility grid-home-ext {\n  grid-template-columns: minmax(0, 1.45fr) minmax(0, 1fr);\n}`,
]

export const renderTheme = (): string => {
  const theme = [
    "@theme static {",
    "  --*: initial;",
    `  --spacing: ${tokens.spacingUnit};`,
    ...declarationLines("breakpoint", tokens.breakpoint),
    ...declarationLines("color", tokens.color),
    ...declarationLines("font", tokens.font),
    "  --default-font-family: var(--font-body);",
    "  --default-mono-font-family: var(--font-mono);",
    ...textLines(),
    ...declarationLines("font-weight", tokens.fontWeight),
    ...declarationLines("tracking", tokens.tracking),
    ...declarationLines("leading", tokens.leading),
    ...declarationLines("radius", tokens.radius),
    ...declarationLines("container", tokens.container),
    ...declarationLines("spacing", tokens.controlHeight),
    ...declarationLines("border-width", tokens.borderWidth),
    ...declarationLines("shadow", tokens.shadow),
    ...declarationLines("opacity", tokens.opacity),
    ...declarationLines("z-index", tokens.zIndex),
    ...declarationLines("duration", tokens.duration),
    ...declarationLines("ease", tokens.ease),
    "  --default-transition-duration: var(--duration-base);",
    "  --default-transition-timing-function: var(--ease-standard);",
    "  --animate-pulse: pulse var(--duration-pulse) var(--ease-pulse) infinite;",
    "  @keyframes pulse {",
    "    50% {",
    "      opacity: var(--opacity-faint);",
    "    }",
    "  }",
    "}",
  ]
  const utilities = [
    ...borderUtilities(),
    ...singleValueUtilities("opacity", "opacity", "opacity", tokens.opacity),
    ...singleValueUtilities("z", "z-index", "z-index", tokens.zIndex),
    ...singleValueUtilities("duration", "duration", "transition-duration", tokens.duration),
    ...surfaceUtilities(),
  ]
  return [theme.join("\n"), ...utilities].join("\n\n") + "\n"
}

export const renderFavicon = (): string =>
  [
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">',
    "  <defs>",
    '    <linearGradient id="lubanpng-mark-grad" x1="0" y1="0" x2="64" y2="64" gradientUnits="userSpaceOnUse">',
    `      <stop stop-color="${tokens.color.brand}"/>`,
    `      <stop offset="1" stop-color="${tokens.color["brand-cyan"]}"/>`,
    "    </linearGradient>",
    "  </defs>",
    '  <rect width="64" height="64" rx="18" fill="url(#lubanpng-mark-grad)"/>',
    `  <rect x="13" y="13" width="27" height="27" rx="7" stroke="${tokens.color.surface}" stroke-width="4" stroke-opacity="0.55"/>`,
    `  <rect x="24" y="24" width="27" height="27" rx="7" fill="${tokens.color.surface}"/>`,
    `  <path d="M33 37.5L37.5 42L44.5 33.5" stroke="${tokens.color.brand}" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>`,
    "</svg>",
    "",
  ].join("\n")
