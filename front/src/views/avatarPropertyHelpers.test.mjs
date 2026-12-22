import test from 'node:test';
import assert from 'node:assert/strict';
import {
  getElementMeta,
  getPositionName,
  summarizeArtifactSets,
  formatScore,
  formatRefreshedAt,
  isSubPropertyHighlighted,
  filterAvatars,
  getAvailableElements,
  getRarityClass,
  selectShowcaseProperties,
  formatShortPropName,
  formatUpgradeTimes,
  getUpgradeTimesTier,
  formatSubPropertyTitle,
} from './avatarPropertyHelpers.js';

test('getElementMeta normalizes English, Chinese and unknown elements', () => {
  assert.deepEqual(getElementMeta('Pyro'), {
    key: 'Pyro',
    label: '火',
    colorVar: 'var(--elem-pyro)',
  });
  assert.deepEqual(getElementMeta('hydro'), {
    key: 'Hydro',
    label: '水',
    colorVar: 'var(--elem-hydro)',
  });
  assert.deepEqual(getElementMeta('草'), {
    key: 'Dendro',
    label: '草',
    colorVar: 'var(--elem-dendro)',
  });
  assert.deepEqual(getElementMeta('雷元素'), {
    key: 'Electro',
    label: '雷',
    colorVar: 'var(--elem-electro)',
  });
  assert.deepEqual(getElementMeta('Quantum'), {
    key: 'Quantum',
    label: 'Quantum',
    colorVar: 'var(--text-secondary)',
  });
  assert.deepEqual(getElementMeta(''), {
    key: '',
    label: '未知',
    colorVar: 'var(--text-secondary)',
  });
});

test('getPositionName prefers positionName and falls back by position index', () => {
  assert.equal(getPositionName(1, '魔女的炎之花'), '魔女的炎之花');
  assert.equal(getPositionName(1, ''), '生之花');
  assert.equal(getPositionName(2, '   '), '死之羽');
  assert.equal(getPositionName(3, null), '时之沙');
  assert.equal(getPositionName(4), '空之杯');
  assert.equal(getPositionName(5), '理之冠');
  assert.equal(getPositionName(9), '部位 9');
});

test('summarizeArtifactSets aggregates 4-piece, 2+2 and ignores 1-piece scatter sets', () => {
  assert.deepEqual(
    summarizeArtifactSets([
      { setName: '炽烈的炎之魔女' },
      { setName: '炽烈的炎之魔女' },
      { setName: '炽烈的炎之魔女' },
      { setName: '炽烈的炎之魔女' },
      { setName: '角斗士的终幕礼' },
    ]),
    [{ name: '炽烈的炎之魔女', count: 4 }],
  );

  assert.deepEqual(
    summarizeArtifactSets([
      { setName: '绝缘之旗印' },
      { setName: '绝缘之旗印' },
      { setName: '追忆之注连' },
      { setName: '追忆之注连' },
      { setName: '流浪大地的乐团' },
    ]),
    [
      { name: '绝缘之旗印', count: 2 },
      { name: '追忆之注连', count: 2 },
    ],
  );

  assert.deepEqual(
    summarizeArtifactSets([
      { setName: 'A' },
      { setName: 'B' },
      { setName: 'C' },
      { setName: '' },
    ]),
    [],
  );
});

test('formatScore handles numbers, zero and invalid values', () => {
  assert.equal(formatScore(242.84), '242.8');
  assert.equal(formatScore(0), '0.0');
  assert.equal(formatScore(null), '');
  assert.equal(formatScore(undefined), '');
  assert.equal(formatScore(Number.NaN), '');
});

test('formatRefreshedAt formats Unix seconds and rejects invalid timestamps', () => {
  assert.equal(formatRefreshedAt(0), '');
  assert.equal(formatRefreshedAt(null), '');
  assert.equal(formatRefreshedAt(-1), '');
  const d = new Date(2026, 11, 18, 8, 5, 0);
  const unix = Math.floor(d.getTime() / 1000);
  assert.equal(formatRefreshedAt(unix), '2026.12.18 08:05');
});

test('isSubPropertyHighlighted respects recommended stats and Kokomi crit exclusion', () => {
  assert.equal(isSubPropertyHighlighted('生命值百分比', ['生命值百分比', '元素精通'], 10000046), true);
  assert.equal(isSubPropertyHighlighted('暴击率', ['生命值百分比'], 10000046), true);
  assert.equal(isSubPropertyHighlighted('暴击伤害', ['生命值百分比'], 10000046), true);
  assert.equal(isSubPropertyHighlighted('防御力', ['生命值百分比'], 10000046), false);

  // 珊瑚宫心海 (10000054) 双暴不额外高亮，仅在明确推荐时高亮
  assert.equal(isSubPropertyHighlighted('暴击率', ['生命值百分比', '元素充能效率'], 10000054), false);
  assert.equal(isSubPropertyHighlighted('暴击伤害', ['生命值百分比', '元素充能效率'], 10000054), false);
  assert.equal(isSubPropertyHighlighted('元素充能效率', ['生命值百分比', '元素充能效率'], 10000054), true);
});

test('filterAvatars and getAvailableElements filter and sort elements properly', () => {
  const roster = [
    { id: 10000046, name: '胡桃', element: 'Pyro' },
    { id: 10000060, name: '夜兰', element: 'Hydro' },
    { id: 10000047, name: '枫原万叶', element: '风' },
    { id: 10000089, name: '芙宁娜', element: 'Hydro' },
  ];

  assert.deepEqual(
    filterAvatars(roster, { query: '胡', element: 'all' }).map((a) => a.id),
    [10000046],
  );
  assert.deepEqual(
    filterAvatars(roster, { query: '', element: 'Hydro' }).map((a) => a.id),
    [10000060, 10000089],
  );
  assert.deepEqual(
    filterAvatars(roster, { query: '芙', element: 'Hydro' }).map((a) => a.id),
    [10000089],
  );
  assert.deepEqual(
    filterAvatars(roster, { query: '', element: 'Anemo' }).map((a) => a.id),
    [10000047],
  );

  assert.deepEqual(
    getAvailableElements(roster).map((opt) => ({ value: opt.value, label: opt.label })),
    [
      { value: 'all', label: '全部' },
      { value: 'Pyro', label: '火' },
      { value: 'Hydro', label: '水' },
      { value: 'Anemo', label: '风' },
    ],
  );
});

test('getRarityClass maps star ratings 1 through 5+', () => {
  assert.equal(getRarityClass(5), 'is-rarity-5');
  assert.equal(getRarityClass(105), 'is-rarity-5');
  assert.equal(getRarityClass(4), 'is-rarity-4');
  assert.equal(getRarityClass(3), 'is-rarity-3');
  assert.equal(getRarityClass(2), 'is-rarity-2');
  assert.equal(getRarityClass(1), 'is-rarity-1');
  assert.equal(getRarityClass(0), 'is-rarity-1');
  assert.equal(getRarityClass(undefined), 'is-rarity-1');
});

test('selectShowcaseProperties filters zero healing stats and keeps positive or fallback damage bonus', () => {
  const baseProps = [
    { name: '生命值上限', value: '18059' },
    { name: '攻击力', value: '2238' },
    { name: '防御力', value: '982' },
    { name: '元素精通', value: '44' },
    { name: '暴击率', value: '43.1%' },
    { name: '暴击伤害', value: '239.7%' },
    { name: '治疗加成', value: '0.0%' },
    { name: '受治疗加成', value: '0.0%' },
    { name: '元素充能效率', value: '122.0%' },
  ];

  // All bonus stats 0 -> keeps first damage bonus fallback (8 items total)
  const allZero = selectShowcaseProperties([
    ...baseProps,
    { name: '冰元素伤害加成', value: '0.0%' },
  ]);
  assert.equal(allZero.length, 8);
  assert.equal(allZero.some((p) => p.name === '治疗加成'), false);
  assert.equal(allZero.some((p) => p.name === '受治疗加成'), false);
  assert.equal(allZero[7].name, '冰元素伤害加成');

  // Positive elemental bonus -> keeps positive ones, drops 0.0% healing
  const cryoBuild = selectShowcaseProperties([
    ...baseProps,
    { name: '冰元素伤害加成', value: '61.6%' },
  ]);
  assert.equal(cryoBuild.length, 8);
  assert.equal(cryoBuild[7].value, '61.6%');

  // Positive healing bonus -> kept
  const healerBuild = selectShowcaseProperties([
    { name: '生命值上限', value: '38000' },
    { name: '治疗加成', value: '35.9%' },
    { name: '受治疗加成', value: '0.0%' },
    { name: '水元素伤害加成', value: '0.0%' },
  ]);
  assert.deepEqual(
    healerBuild.map((p) => p.name),
    ['生命值上限', '治疗加成'],
  );
});

test('formatShortPropName compacts verbose artifact stat labels', () => {
  assert.equal(formatShortPropName('生命值百分比'), '生命%');
  assert.equal(formatShortPropName('攻击力百分比'), '攻击%');
  assert.equal(formatShortPropName('防御力百分比'), '防御%');
  assert.equal(formatShortPropName('元素充能效率'), '充能效率');
  assert.equal(formatShortPropName('冰元素伤害加成'), '冰伤加成');
  assert.equal(formatShortPropName('物理伤害加成'), '物伤加成');
  assert.equal(formatShortPropName('暴击伤害'), '暴击伤害');
  assert.equal(formatShortPropName(''), '');
});

test('formatUpgradeTimes, getUpgradeTimesTier and formatSubPropertyTitle handle times safely', () => {
  assert.equal(formatUpgradeTimes(3), '+3');
  assert.equal(formatUpgradeTimes(1), '+1');
  assert.equal(formatUpgradeTimes(0), '+0');
  assert.equal(formatUpgradeTimes(-1), '');
  assert.equal(formatUpgradeTimes(null), '');
  assert.equal(formatUpgradeTimes(undefined), '');
  assert.equal(formatUpgradeTimes(1.5), '');

  assert.equal(getUpgradeTimesTier(5), 'high');
  assert.equal(getUpgradeTimesTier(4), 'high');
  assert.equal(getUpgradeTimesTier(3), 'mid');
  assert.equal(getUpgradeTimesTier(2), 'mid');
  assert.equal(getUpgradeTimesTier(1), 'low');
  assert.equal(getUpgradeTimesTier(0), 'zero');
  assert.equal(getUpgradeTimesTier(-1), '');
  assert.equal(getUpgradeTimesTier(undefined), '');

  assert.equal(
    formatSubPropertyTitle({ name: '暴击伤害', value: '28.8%', times: 3 }, true),
    '暴击伤害（计分有效词条） · 强化 3 次',
  );
  assert.equal(
    formatSubPropertyTitle({ name: '防御力', value: '39', times: 0 }, false),
    '防御力 · 未强化',
  );
  assert.equal(
    formatSubPropertyTitle({ name: '攻击力', value: '19' }, false),
    '攻击力',
  );
});
