<script setup>
import { ref, computed } from 'vue';
import PageHeader from '../components/PageHeader.vue';
import FilterChips from '../components/FilterChips.vue';
import SearchBox from '../components/SearchBox.vue';
import AppIcon from '../components/AppIcon.vue';

const MONSTERS = [
  { id: 'ruin-guard', name: '遗迹守卫', cat: '自律机关', res: '物理抗性 70% · 全元素 10%', drops: '混沌装置 / 混沌回路 / 混沌炉心' },
  { id: 'consecrated', name: '圣骸赤鹫', cat: '异种魔兽', res: '火元素抗性 70% · 其余 40%', drops: '残毁的横脊 / 密固的横脊' },
  { id: 'azhdaha', name: '若陀龙王', cat: '值得铭记的强敌', res: '岩元素抗性 70% · 物理 40%', drops: '龙王之冕 / 血玉之枝 / 鎏金之鳞' },
];

const catFilter = ref('全部');
const keyword = ref('');
const selectedId = ref('ruin-guard');

const list = computed(() =>
  MONSTERS.filter((m) =>
    (catFilter.value === '全部' || m.cat === catFilter.value) &&
    (!keyword.value || m.name.includes(keyword.value))
  )
);
const cur = computed(() => list.value.find((m) => m.id === selectedId.value) || list.value[0] || MONSTERS[0]);
</script>

<template>
  <div class="page-container">
    <PageHeader
      icon="/assets/navigation/WikiMonster.png"
      title="怪物图鉴（开发中）"
      subtitle="浏览原魔分类、元素抗性分布与讨伐掉落物"
    />

    <div class="page-header">
      <FilterChips v-model="catFilter" :options="['全部', '自律机关', '异种魔兽', '值得铭记的强敌'].map((c) => ({ value: c, label: c }))" />
      <SearchBox v-model="keyword" placeholder="搜索怪物名称..." />
    </div>

    <div class="split-layout">
      <aside class="card roster-list">
        <div v-if="list.length === 0" class="empty-state wiki-empty-list">
          <AppIcon name="inbox" :size="24" :stroke-width="1.5" class="empty-state-icon" />
          <small>未找到匹配的怪物</small>
        </div>
        <button
          v-for="m in list"
          :key="m.id"
          type="button"
          :class="['roster-item', { active: m.id === cur.id }]"
          @click="selectedId = m.id"
        >
          <span class="avatar-circle">{{ m.name.slice(0, 1) }}</span>
          <div>
            <strong>{{ m.name }}</strong>
            <small class="page-header-subtitle">{{ m.cat }}</small>
          </div>
        </button>
      </aside>

      <section class="card page-container">
        <h2 class="page-header-title">{{ cur.name }}</h2>
        <small>分类：{{ cur.cat }}</small>
        <div class="inset kv-item"><small>抗性信息</small><strong>{{ cur.res }}</strong></div>
        <div class="inset kv-item"><small>主要掉落</small><strong>{{ cur.drops }}</strong></div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.wiki-empty-list {
  padding: 24px 12px;
}
</style>
