import test from 'node:test';
import assert from 'node:assert/strict';
import {
  contrastRatio,
  pickInverseTextColor,
  adjustHslForContrast,
  normalizeInlineColor,
  parseCssColor,
  rgbToHsl,
} from './contrast.js';

test('pickInverseTextColor chooses light text on dark accents and dark text on bright accents', () => {
  assert.equal(pickInverseTextColor({ r: 28, g: 58, b: 140 }), '#ffffff');
  assert.equal(pickInverseTextColor({ r: 105, g: 201, b: 241 }), '#0e1720');
  assert.equal(pickInverseTextColor({ r: 245, g: 211, b: 125 }), '#0e1720');
});

test('adjustHslForContrast lifts dark colors on dark background and darkens light colors on light background', () => {
  const darkBg = { r: 20, g: 24, b: 36 };
  const darkBlueHsl = rgbToHsl(26, 69, 168);
  const lifted = adjustHslForContrast(darkBlueHsl, darkBg, 4.5, true);
  assert.ok(contrastRatio(lifted, darkBg) >= 4.5);

  const lightBg = { r: 248, g: 250, b: 252 };
  const brightGoldHsl = rgbToHsl(243, 210, 134);
  const darkened = adjustHslForContrast(brightGoldHsl, lightBg, 4.5, false);
  assert.ok(contrastRatio(darkened, lightBg) >= 4.5);
});

test('normalizeInlineColor strips low-contrast neutrals and adapts saturated colors to >= 4.5:1', () => {
  assert.equal(normalizeInlineColor('#222222', 'dark'), null);
  assert.equal(normalizeInlineColor('rgb(0, 0, 0)', 'dark'), null);
  assert.equal(normalizeInlineColor('#f5f5f5', 'light'), null);

  const adaptedDark = normalizeInlineColor('#1a45a8', 'dark');
  assert.ok(adaptedDark && adaptedDark.startsWith('rgb('));
  const darkParsed = parseCssColor(adaptedDark);
  assert.ok(contrastRatio(darkParsed, { r: 20, g: 24, b: 36 }) >= 4.5);

  const adaptedLight = normalizeInlineColor('#f3d286', 'light');
  assert.ok(adaptedLight && adaptedLight.startsWith('rgb('));
  const lightParsed = parseCssColor(adaptedLight);
  assert.ok(contrastRatio(lightParsed, { r: 248, g: 250, b: 252 }) >= 4.5);
});
