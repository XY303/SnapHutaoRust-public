const NAMED_COLORS = {
  black: { r: 0, g: 0, b: 0 },
  white: { r: 255, g: 255, b: 255 },
  red: { r: 255, g: 0, b: 0 },
  green: { r: 0, g: 128, b: 0 },
  blue: { r: 0, g: 0, b: 255 },
  yellow: { r: 255, g: 255, b: 0 },
  orange: { r: 255, g: 165, b: 0 },
  purple: { r: 128, g: 0, b: 128 },
  gray: { r: 128, g: 128, b: 128 },
  grey: { r: 128, g: 128, b: 128 },
};

export function rgbToHsl(r, g, b) {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  let h = 0;
  let s = 0;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    switch (max) {
      case r:
        h = (g - b) / d + (g < b ? 6 : 0);
        break;
      case g:
        h = (b - r) / d + 2;
        break;
      default:
        h = (r - g) / d + 4;
        break;
    }
    h *= 60;
  }
  return { h, s, l };
}

export function hslToRgb(h, s, l) {
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  let r1 = 0;
  let g1 = 0;
  let b1 = 0;
  if (h < 60) [r1, g1, b1] = [c, x, 0];
  else if (h < 120) [r1, g1, b1] = [x, c, 0];
  else if (h < 180) [r1, g1, b1] = [0, c, x];
  else if (h < 240) [r1, g1, b1] = [0, x, c];
  else if (h < 300) [r1, g1, b1] = [x, 0, c];
  else [r1, g1, b1] = [c, 0, x];
  return [
    Math.round((r1 + m) * 255),
    Math.round((g1 + m) * 255),
    Math.round((b1 + m) * 255),
  ];
}

export function relativeLuminance(r, g, b) {
  const toLinear = (v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
}

export function contrastRatio(rgbA, rgbB) {
  const lA = relativeLuminance(rgbA.r, rgbA.g, rgbA.b);
  const lB = relativeLuminance(rgbB.r, rgbB.g, rgbB.b);
  const lighter = Math.max(lA, lB);
  const darker = Math.min(lA, lB);
  return (lighter + 0.05) / (darker + 0.05);
}

export function parseCssColor(str) {
  if (!str || typeof str !== 'string') return null;
  const trimmed = str.trim().toLowerCase();
  if (NAMED_COLORS[trimmed]) {
    return { ...NAMED_COLORS[trimmed], a: 1 };
  }
  const hexMatch = trimmed.match(/^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i);
  if (hexMatch) {
    const hex = hexMatch[1];
    if (hex.length === 3 || hex.length === 4) {
      const r = parseInt(hex[0] + hex[0], 16);
      const g = parseInt(hex[1] + hex[1], 16);
      const b = parseInt(hex[2] + hex[2], 16);
      const a = hex.length === 4 ? parseInt(hex[3] + hex[3], 16) / 255 : 1;
      return { r, g, b, a };
    }
    const r = parseInt(hex.slice(0, 2), 16);
    const g = parseInt(hex.slice(2, 4), 16);
    const b = parseInt(hex.slice(4, 6), 16);
    const a = hex.length === 8 ? parseInt(hex.slice(6, 8), 16) / 255 : 1;
    return { r, g, b, a };
  }
  const rgbMatch = trimmed.match(
    /^rgba?\(\s*(\d{1,3})\s*[,\s]\s*(\d{1,3})\s*[,\s]\s*(\d{1,3})(?:\s*[,/]\s*([0-9.]+%?))?\s*\)$/
  );
  if (rgbMatch) {
    const r = Math.min(255, Number(rgbMatch[1]));
    const g = Math.min(255, Number(rgbMatch[2]));
    const b = Math.min(255, Number(rgbMatch[3]));
    let a = 1;
    if (rgbMatch[4] !== undefined) {
      a = rgbMatch[4].endsWith('%') ? parseFloat(rgbMatch[4]) / 100 : parseFloat(rgbMatch[4]);
    }
    return { r, g, b, a: Number.isFinite(a) ? Math.max(0, Math.min(1, a)) : 1 };
  }
  return null;
}

export function pickInverseTextColor(bgRgb, darkHex = '#0e1720', lightHex = '#ffffff') {
  const darkRgb = parseCssColor(darkHex) || { r: 14, g: 23, b: 32 };
  const lightRgb = parseCssColor(lightHex) || { r: 255, g: 255, b: 255 };
  return contrastRatio(bgRgb, darkRgb) >= contrastRatio(bgRgb, lightRgb) ? darkHex : lightHex;
}

export function adjustHslForContrast(hsl, bgRgb, minRatio = 4.5, preferLight = true) {
  const [initR, initG, initB] = hslToRgb(hsl.h, hsl.s, hsl.l);
  if (contrastRatio({ r: initR, g: initG, b: initB }, bgRgb) >= minRatio) {
    return { r: initR, g: initG, b: initB };
  }

  const targetEnd = preferLight ? 1 : 0;
  let lo = preferLight ? hsl.l : 0;
  let hi = preferLight ? 1 : hsl.l;
  let best = hslToRgb(hsl.h, hsl.s, targetEnd);

  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2;
    const [r, g, b] = hslToRgb(hsl.h, hsl.s, mid);
    const ratio = contrastRatio({ r, g, b }, bgRgb);
    if (ratio >= minRatio) {
      best = [r, g, b];
      if (preferLight) {
        hi = mid;
      } else {
        lo = mid;
      }
    } else if (preferLight) {
      lo = mid;
    } else {
      hi = mid;
    }
  }

  return { r: best[0], g: best[1], b: best[2] };
}

export function normalizeInlineColor(colorStr, theme = 'dark') {
  const parsed = parseCssColor(colorStr);
  if (!parsed || parsed.a <= 0) return null;

  const isLight = theme === 'light';
  const bg = isLight ? { r: 248, g: 250, b: 252 } : { r: 20, g: 24, b: 36 };
  if (contrastRatio(parsed, bg) >= 4.5) {
    return colorStr.trim();
  }

  const hsl = rgbToHsl(parsed.r, parsed.g, parsed.b);
  if (hsl.s < 0.15) {
    return null;
  }

  const adjusted = adjustHslForContrast(hsl, bg, 4.5, !isLight);
  return `rgb(${adjusted.r}, ${adjusted.g}, ${adjusted.b})`;
}

export function normalizeRichTextHtml(html, theme = 'dark') {
  if (!html || typeof html !== 'string') return '';
  if (typeof DOMParser === 'undefined') return html;

  const doc = new DOMParser().parseFromString(html, 'text/html');
  const elements = doc.body.querySelectorAll('*');
  for (const el of elements) {
    el.style.removeProperty('background');
    el.style.removeProperty('background-color');
    el.removeAttribute('bgcolor');

    const rawColor = el.style.color || el.getAttribute('color');
    if (!rawColor) continue;

    const normalized = normalizeInlineColor(rawColor, theme);
    el.removeAttribute('color');
    if (normalized === null) {
      el.style.removeProperty('color');
    } else if (normalized !== rawColor.trim()) {
      el.style.color = normalized;
    }
  }

  return doc.body.innerHTML;
}
