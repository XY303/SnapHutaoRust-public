export const ELEMENT_ORDER = ['Pyro', 'Hydro', 'Anemo', 'Electro', 'Dendro', 'Cryo', 'Geo'];

const ELEMENT_DEFS = [
  { key: 'Pyro', label: '火', colorVar: 'var(--elem-pyro)', aliases: ['pyro', '火', '火元素'] },
  { key: 'Hydro', label: '水', colorVar: 'var(--elem-hydro)', aliases: ['hydro', '水', '水元素'] },
  { key: 'Anemo', label: '风', colorVar: 'var(--elem-anemo)', aliases: ['anemo', '风', '风元素'] },
  { key: 'Electro', label: '雷', colorVar: 'var(--elem-electro)', aliases: ['electro', '雷', '雷元素'] },
  { key: 'Dendro', label: '草', colorVar: 'var(--elem-dendro)', aliases: ['dendro', '草', '草元素'] },
  { key: 'Cryo', label: '冰', colorVar: 'var(--elem-cryo)', aliases: ['cryo', '冰', '冰元素'] },
  { key: 'Geo', label: '岩', colorVar: 'var(--elem-geo)', aliases: ['geo', '岩', '岩元素'] },
];

export const ELEMENT_META = Object.fromEntries(
  ELEMENT_DEFS.flatMap(({ key, label, colorVar, aliases }) => {
    const meta = { key, label, colorVar };
    return [
      [key, meta],
      ...aliases.map((alias) => [alias, meta]),
    ];
  }),
);

const POSITION_NAMES = {
  1: '生之花',
  2: '死之羽',
  3: '时之沙',
  4: '空之杯',
  5: '理之冠',
};

const KOKOMI_ID = 10000054;
const CRIT_PROP_NAMES = new Set(['暴击率', '暴击伤害']);

/**
 * 规范化元素名称并提取显示标签与主题颜色变量。
 */
export function getElementMeta(element) {
  const raw = typeof element === 'string' ? element.trim() : '';
  if (!raw) {
    return { key: '', label: '未知', colorVar: 'var(--text-secondary)' };
  }
  const normalized = ELEMENT_META[raw.toLowerCase()];
  if (normalized) {
    return normalized;
  }
  return { key: raw, label: raw, colorVar: 'var(--text-secondary)' };
}

/**
 * 获取圣遗物部位名称（优先使用后端返回的 positionName，缺失时按位置编号兜底）。
 */
export function getPositionName(position, positionName = '') {
  const trimmed = typeof positionName === 'string' ? positionName.trim() : '';
  if (trimmed) return trimmed;
  return POSITION_NAMES[position] || `部位 ${position}`;
}

/**
 * 统计已生效的圣遗物套装（2件套及以上），按件数降序排列，同件数保持首次出现顺序。
 */
export function summarizeArtifactSets(reliquaries) {
  if (!Array.isArray(reliquaries) || reliquaries.length === 0) return [];
  const counts = new Map();
  for (const relic of reliquaries) {
    const name = typeof relic?.setName === 'string' ? relic.setName.trim() : '';
    if (!name) continue;
    counts.set(name, (counts.get(name) || 0) + 1);
  }
  return Array.from(counts.entries())
    .filter(([, count]) => count >= 2)
    .sort((a, b) => b[1] - a[1])
    .map(([name, count]) => ({ name, count }));
}

/**
 * 格式化圣遗物评分（保留 1 位小数），无效值返回空字符串。
 */
export function formatScore(score) {
  return typeof score === 'number' && Number.isFinite(score) ? score.toFixed(1) : '';
}

/**
 * 将 Unix 秒级时间戳格式化为 `YYYY.MM.DD HH:mm`。
 */
export function formatRefreshedAt(unixSeconds) {
  if (typeof unixSeconds !== 'number' || !Number.isFinite(unixSeconds) || unixSeconds <= 0) {
    return '';
  }
  const d = new Date(unixSeconds * 1000);
  if (Number.isNaN(d.getTime())) return '';
  const yyyy = d.getFullYear();
  const mm = String(d.getMonth() + 1).padStart(2, '0');
  const dd = String(d.getDate()).padStart(2, '0');
  const hh = String(d.getHours()).padStart(2, '0');
  const min = String(d.getMinutes()).padStart(2, '0');
  return `${yyyy}.${mm}.${dd} ${hh}:${min}`;
}

/**
 * 判断圣遗物副词条是否属于推荐/计分有效词条（心海 10000054 仅按推荐词条高亮，双暴不额外高亮）。
 */
export function isSubPropertyHighlighted(subPropName, recommendedSubProperties = [], avatarId = 0) {
  const name = typeof subPropName === 'string' ? subPropName.trim() : '';
  if (!name) return false;
  if (Array.isArray(recommendedSubProperties) && recommendedSubProperties.includes(name)) {
    return true;
  }
  return avatarId !== KOKOMI_ID && CRIT_PROP_NAMES.has(name);
}

/**
 * 按名称关键词与规范化元素筛选角色列表。
 */
export function filterAvatars(avatars, { query = '', element = 'all' } = {}) {
  if (!Array.isArray(avatars)) return [];
  const q = typeof query === 'string' ? query.trim().toLowerCase() : '';
  const targetElement = element && element !== 'all' ? getElementMeta(element).key : 'all';

  return avatars.filter((avatar) => {
    if (!avatar) return false;
    if (targetElement !== 'all' && getElementMeta(avatar.element).key !== targetElement) {
      return false;
    }
    if (q) {
      const name = typeof avatar.name === 'string' ? avatar.name.toLowerCase() : '';
      if (!name.includes(q)) return false;
    }
    return true;
  });
}

/**
 * 从当前角色列表中提取可用的元素筛选项，按七元素标准顺序排列。
 */
export function getAvailableElements(avatars) {
  const options = [{ value: 'all', label: '全部', colorVar: '' }];
  if (!Array.isArray(avatars) || avatars.length === 0) return options;

  const present = new Map();
  for (const avatar of avatars) {
    const meta = getElementMeta(avatar?.element);
    if (meta.key && !present.has(meta.key)) {
      present.set(meta.key, meta);
    }
  }

  for (const key of ELEMENT_ORDER) {
    const meta = present.get(key);
    if (meta) {
      options.push({ value: meta.key, label: meta.label, colorVar: meta.colorVar });
      present.delete(key);
    }
  }

  for (const meta of present.values()) {
    options.push({ value: meta.key, label: meta.label, colorVar: meta.colorVar });
  }

  return options;
}

/**
 * 根据星级返回对应的稀有度样式类名（1~5 星）。
 */
export function getRarityClass(rarity) {
  const star = Number(rarity);
  if (star >= 5) return 'is-rarity-5';
  if (star === 4) return 'is-rarity-4';
  if (star === 3) return 'is-rarity-3';
  if (star === 2) return 'is-rarity-2';
  return 'is-rarity-1';
}

const CORE_SHOWCASE_PROPS = new Set([
  '生命值上限',
  '攻击力',
  '防御力',
  '元素精通',
  '暴击率',
  '暴击伤害',
  '元素充能效率',
]);

function parsePropNumber(value) {
  if (typeof value === 'number') return Number.isFinite(value) ? value : 0;
  if (typeof value !== 'string') return 0;
  const num = Number.parseFloat(value.replace(/[,%\s]/g, ''));
  return Number.isFinite(num) ? num : 0;
}

function isDamageBonusProp(name) {
  return typeof name === 'string' && (name.endsWith('元素伤害加成') || name === '物理伤害加成');
}

/**
 * 筛选展柜核心面板属性：保留 7 项基础面板 + 数值大于 0 的次级加成；
 * 若所有加成均 <= 0，保留首条元素/物理伤害加成以维持 2×4 均衡网格。
 */
export function selectShowcaseProperties(properties) {
  if (!Array.isArray(properties) || properties.length === 0) return [];
  const hasPositiveBonus = properties.some(
    (p) => p && !CORE_SHOWCASE_PROPS.has(p.name) && parsePropNumber(p.value) > 0,
  );

  const selected = [];
  let keptFallbackDamage = false;
  for (const prop of properties) {
    if (!prop || !prop.name) continue;
    if (CORE_SHOWCASE_PROPS.has(prop.name)) {
      selected.push(prop);
      continue;
    }
    if (parsePropNumber(prop.value) > 0) {
      selected.push(prop);
      continue;
    }
    if (!hasPositiveBonus && !keptFallbackDamage && isDamageBonusProp(prop.name)) {
      selected.push(prop);
      keptFallbackDamage = true;
    }
  }
  return selected;
}

const SHORT_PROP_NAMES = {
  生命值百分比: '生命%',
  攻击力百分比: '攻击%',
  防御力百分比: '防御%',
  元素充能效率: '充能效率',
  物理伤害加成: '物伤加成',
};

/**
 * 精简圣遗物属性名称以适应紧凑展柜卡片，保留完整原名用于 tooltip。
 */
export function formatShortPropName(name) {
  if (typeof name !== 'string') return '';
  const trimmed = name.trim();
  if (!trimmed) return '';
  if (SHORT_PROP_NAMES[trimmed]) return SHORT_PROP_NAMES[trimmed];
  if (trimmed.endsWith('元素伤害加成')) {
    return `${trimmed.slice(0, -'元素伤害加成'.length)}伤加成`;
  }
  return trimmed;
}

/**
 * 格式化圣遗物副词条强化次数（当后端返回 times >= 0 时显示 `+N`，缺失时不显示）。
 */
export function formatUpgradeTimes(times) {
  if (typeof times !== 'number' || !Number.isInteger(times) || times < 0) return '';
  return `+${times}`;
}

/**
 * 根据圣遗物副词条强化次数返回强调分级：high (4~5)、mid (2~3)、low (1)、zero (0)。
 */
export function getUpgradeTimesTier(times) {
  if (typeof times !== 'number' || !Number.isInteger(times) || times < 0) return '';
  if (times >= 4) return 'high';
  if (times >= 2) return 'mid';
  if (times === 1) return 'low';
  return 'zero';
}

/**
 * 生成圣遗物副词条完整提示文案（含计分有效与强化次数信息）。
 */
export function formatSubPropertyTitle(sub, isHighlighted = false) {
  const name = typeof sub?.name === 'string' ? sub.name.trim() : '';
  if (!name) return '';
  const base = isHighlighted ? `${name}（计分有效词条）` : name;
  const times = sub?.times;
  if (typeof times !== 'number' || !Number.isInteger(times) || times < 0) {
    return base;
  }
  return times > 0 ? `${base} · 强化 ${times} 次` : `${base} · 未强化`;
}
