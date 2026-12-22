<script setup>
import { ref, computed } from 'vue';
import PageHeader from '../components/PageHeader.vue';
import FilterChips from '../components/FilterChips.vue';
import SearchBox from '../components/SearchBox.vue';
import AppIcon from '../components/AppIcon.vue';

const WEAPONS = [
  { id: 'homa', name: '护摩之杖', type: '长柄武器', rarity: 5, baseAtk: 608, subStat: '暴击伤害 66.2%', effect: '生命值提升 20% / 25% / 30% / 35% / 40%，并基于生命值上限获得攻击力加成。' },
  { id: 'aqua', name: '若水', type: '弓', rarity: 5, baseAtk: 542, subStat: '暴击伤害 88.2%', effect: '生命值提升 16% / 20% / 24% / 28% / 32%，周围存在敌人时伤害提升 20% 起。' },
  { id: 'splendor', name: '静水流涌之辉', type: '单手剑', rarity: 5, baseAtk: 542, subStat: '暴击伤害 88.2%', effect: '生命值变化时提升元素战技伤害与生命值上限。' },
  { id: 'favonius', name: '西风剑', type: '单手剑', rarity: 4, baseAtk: 454, subStat: '元素充能效率 61.3%', effect: '暴击时有概率产生少量元素微粒，为角色恢复 6 点元素能量。' },
];

const typeFilter = ref('全部');
const keyword = ref('');
const selectedId = ref('homa');
const refine = ref(1);

const list = computed(() =>
  WEAPONS.filter((w) =>
    (typeFilter.value === '全部' || w.type === typeFilter.value) &&
    (!keyword.value || w.name.includes(keyword.value))
  )
);
const cur = computed(() => list.value.find((w) => w.id === selectedId.value) || list.value[0] || WEAPONS[0]);
</script>

<template>
  <div class="page-container">
    <PageHeader
      icon="/assets/navigation/WikiWeapon.png"
      title="武器图鉴（开发中）"
      subtitle="查看武器 90 级基础面板、精炼特效与突破素材"
    />

    <div class="page-header">
      <FilterChips v-model="typeFilter" :options="['全部', '单手剑', '长柄武器', '弓'].map((t) => ({ value: t, label: t }))" />
      <SearchBox v-model="keyword" placeholder="搜索武器名称..." />
    </div>

    <div class="split-layout">
      <aside class="card roster-list">
        <div v-if="list.length === 0" class="empty-state wiki-empty-list">
          <AppIcon name="inbox" :size="24" :stroke-width="1.5" class="empty-state-icon" />
          <small>未找到匹配的武器</small>
        </div>
        <button
          v-for="w in list"
          :key="w.id"
          type="button"
          :class="['roster-item', { active: w.id === cur.id }]"
          @click="selectedId = w.id"
        >
          <span :class="['badge', w.rarity === 5 ? 'badge-5' : 'badge-4']">{{ w.rarity }}★</span>
          <div>
            <strong>{{ w.name }}</strong>
            <small class="page-header-subtitle">{{ w.type }}</small>
          </div>
        </button>
      </aside>

      <section class="card page-container">
        <div class="kv-item">
          <h2 class="page-header-title">{{ cur.name }}</h2>
          <span :class="['badge', cur.rarity === 5 ? 'badge-5' : 'badge-4']">{{ cur.rarity }}★ {{ cur.type }}</span>
        </div>
        <div class="kv-list">
          <div class="inset kv-item"><small>90级基础攻击力</small><strong>{{ cur.baseAtk }}</strong></div>
          <div class="inset kv-item"><small>副属性</small><strong>{{ cur.subStat }}</strong></div>
        </div>
        <div class="inset kv-item">
          <small>精炼等阶：精炼 {{ refine }} 阶</small>
          <input v-model.number="refine" class="weapon-refine-slider" type="range" min="1" max="5" aria-label="精炼等阶" />
        </div>
        <div class="inset weapon-effect-box">
          <small>武器特效</small>
          <p class="weapon-effect-text">{{ cur.effect }}</p>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.wiki-empty-list {
  padding: 24px 12px;
}

.weapon-refine-slider {
  accent-color: var(--accent);
}

.weapon-effect-box {
  padding: var(--space-3);
}

.weapon-effect-text {
  margin-top: 6px;
  max-width: 72ch;
  line-height: var(--leading-body);
  text-wrap: pretty;
}
</style>
