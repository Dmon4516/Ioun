import { readFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";

const TOKENS_PATH = path.resolve(process.cwd(), "src/styles/tokens.css");
const css = readFileSync(TOKENS_PATH, "utf-8");

/** Extrae las declaraciones `--token: valor;` de un bloque CSS delimitado por selector. */
function parseBlock(selectorPattern: RegExp): Record<string, string> {
  const match = css.match(selectorPattern);
  const body = match?.[1];
  if (!body) {
    throw new Error(`No se encontró el bloque CSS: ${selectorPattern}`);
  }
  const result: Record<string, string> = {};
  const declRe = /(--[a-z0-9-]+)\s*:\s*([^;]+);/gi;
  let decl: RegExpExecArray | null;
  while ((decl = declRe.exec(body)) !== null) {
    const name = decl[1];
    const value = decl[2];
    if (name && value) {
      result[name.toLowerCase()] = value.trim();
    }
  }
  return result;
}

/** Obtiene un token obligatorio o falla con un mensaje claro. */
function requireToken(tokens: Record<string, string>, name: string, scope: string): string {
  const value = tokens[name];
  if (!value) {
    throw new Error(`Falta el token ${name} en ${scope}`);
  }
  return value;
}

/** Convierte un color hexadecimal (#rgb o #rrggbb) a RGB [0..255]. */
function hexToRgb(value: string): [number, number, number] {
  const clean = value.trim().replace(/^#/, "");
  if (clean.length === 3) {
    const r = clean.charAt(0);
    const g = clean.charAt(1);
    const b = clean.charAt(2);
    return [
      Number.parseInt(r + r, 16),
      Number.parseInt(g + g, 16),
      Number.parseInt(b + b, 16),
    ];
  }
  if (clean.length === 6) {
    return [
      Number.parseInt(clean.slice(0, 2), 16),
      Number.parseInt(clean.slice(2, 4), 16),
      Number.parseInt(clean.slice(4, 6), 16),
    ];
  }
  throw new Error(`Color hexadecimal no soportado para cálculo WCAG: ${value}`);
}

/** Convierte un canal sRGB [0..255] a luminancia linealizada. */
function linearChannel(channel: number): number {
  const c = channel / 255;
  return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

/** Calcula luminancia relativa según WCAG 2.1 (sRGB linealizado). */
function relativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex);
  return 0.2126 * linearChannel(r) + 0.7152 * linearChannel(g) + 0.0722 * linearChannel(b);
}

/** Calcula el ratio de contraste WCAG 2.1 entre dos colores sólidos hexadecimales. */
function contrastRatio(fgHex: string, bgHex: string): number {
  const l1 = relativeLuminance(fgHex);
  const l2 = relativeLuminance(bgHex);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

const rootTokens = parseBlock(/:root\s*\{([^}]*)\}/);
const lightTokens = parseBlock(/:root\[data-theme="light"\]\s*\{([^}]*)\}/);
const darkTokens = parseBlock(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/);

const SOLID_SURFACES = [
  "--bg-app",
  "--bg-content",
  "--surface-sheet",
  "--surface-stage",
  "--surface-soft",
  "--surface-paper-warm",
] as const;

describe("tokens.css — Contrato V5", () => {
  it("define los tokens canónicos de layout, Motion v2 y formatos", () => {
    const requiredRoot = [
      "--font-reading",
      "--font-code",
      "--space-1",
      "--space-8",
      "--bar-height",
      "--bar-radius",
      "--status-bar-height",
      "--page-measure",
      "--dur-instant",
      "--dur-micro",
      "--dur-control",
      "--dur-surface",
      "--dur-atmosphere",
      "--ease-calm",
      "--ease-exit",
      "--ease-detent",
      "--z-base",
      "--z-toast",
    ];
    for (const token of requiredRoot) {
      expect(rootTokens[token], `Falta ${token} en :root`).toBeDefined();
    }

    expect(rootTokens["--bar-height"]).toBe("44px");
    expect(rootTokens["--bar-radius"]).toBe("22px");
    expect(rootTokens["--page-measure"]).toBe("640px");

    expect(requireToken(lightTokens, "--accent-text", "light").toLowerCase()).toBe("#005fc7");
    expect(requireToken(lightTokens, "--border-strong", "light").toLowerCase()).toBe("#8a94a6");
    expect(requireToken(darkTokens, "--border-strong", "dark").toLowerCase()).toBe("#596375");
    expect(requireToken(darkTokens, "--paper-warm", "dark").toLowerCase()).toBe("#1d1b17");
    expect(requireToken(darkTokens, "--surface-paper-warm", "dark").toLowerCase()).toBe("#1d1b17");

    for (const formatToken of [
      "--format-pdf",
      "--format-epub",
      "--format-markdown",
      "--format-typst",
      "--format-latex",
    ]) {
      expect(lightTokens[formatToken], `Falta ${formatToken} en light`).toBeDefined();
      expect(darkTokens[formatToken], `Falta ${formatToken} en dark`).toBeDefined();
    }
  });

  it("cumple contraste WCAG AA (≥ 4.5:1) para texto primario y secundario en claro y oscuro", () => {
    for (const [themeName, tokens] of [
      ["light", lightTokens],
      ["dark", darkTokens],
    ] as const) {
      const textPrimary = requireToken(tokens, "--text-primary", themeName);
      const textSecondary = requireToken(tokens, "--text-secondary", themeName);
      for (const surface of SOLID_SURFACES) {
        const bg = requireToken(tokens, surface, themeName);
        const primaryRatio = contrastRatio(textPrimary, bg);
        const secondaryRatio = contrastRatio(textSecondary, bg);

        expect(
          primaryRatio,
          `[${themeName}] --text-primary sobre ${surface}: ${primaryRatio.toFixed(2)}:1 < 4.5:1`,
        ).toBeGreaterThanOrEqual(4.5);
        expect(
          secondaryRatio,
          `[${themeName}] --text-secondary sobre ${surface}: ${secondaryRatio.toFixed(2)}:1 < 4.5:1`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("cumple contraste WCAG AA (≥ 4.5:1) para texto de acento y botones primarios", () => {
    for (const [themeName, tokens] of [
      ["light", lightTokens],
      ["dark", darkTokens],
    ] as const) {
      const accentText = requireToken(tokens, "--accent-text", themeName);
      for (const surface of ["--bg-content", "--surface-sheet", "--surface-soft"] as const) {
        const bg = requireToken(tokens, surface, themeName);
        const ratio = contrastRatio(accentText, bg);
        expect(
          ratio,
          `[${themeName}] --accent-text sobre ${surface}: ${ratio.toFixed(2)}:1 < 4.5:1`,
        ).toBeGreaterThanOrEqual(4.5);
      }

      const onFillRatio = contrastRatio(
        requireToken(tokens, "--accent-on-fill", themeName),
        requireToken(tokens, "--accent-fill-primary", themeName),
      );
      expect(
        onFillRatio,
        `[${themeName}] --accent-on-fill sobre --accent-fill-primary: ${onFillRatio.toFixed(2)}:1 < 4.5:1`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });
});
