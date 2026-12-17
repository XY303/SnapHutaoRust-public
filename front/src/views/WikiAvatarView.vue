<script setup>
import { ref, computed } from 'vue';
import PageHeader from '../components/PageHeader.vue';
import FilterChips from '../components/FilterChips.vue';
import SearchBox from '../components/SearchBox.vue';
import SegmentedControl from '../components/SegmentedControl.vue';
import AppIcon from '../components/AppIcon.vue';

const AVATARS = [
  { id: 'hutao', name: '胡桃', title: '雪霁梅香', element: '火', weapon: '长柄武器', rarity: 5, hp: 15552, atk: 106, def: 876, bonus: '暴击伤害 +38.4%', skill: '往生秘传枪法 · 蝶引来生 · 安神秘法', cons: '1命：处于彼岸蝶舞状态时重击不消耗体力', dish: '幽幽大行军', namecard: '胡桃 · 安神' },
  { id: 'furina', name: '芙宁娜', title: '不休独舞', element: '水', weapon: '单手剑', rarity: 5, hp: 15307, atk: 244, def: 696, bonus: '暴击率 +19.2%', skill: '独舞之邀 · 孤心沙龙 · 万众狂欢', cons: '2命：气氛值获取效率提升 250%', dish: '「普茹斯蒂司」', namecard: '芙宁娜 · 欢宴' },
  { id: 'nahida', name: '纳西妲', title: '白草净华', element: '草', weapon: '法器', rarity: 5, hp: 10360, atk: 299, def: 630, bonus: '元素精通 +115.2', skill: '行相 · 所闻遍计 · 心景幻成', cons: '2命：蕴种印敌人触发燃烧/绽放可暴击', dish: '哈瓦玛玛兹', namecard: '纳西妲 · 仰望' },
  { id: 'kazuha', name: '枫原万叶', title: '红叶逐荒波', element: '风', weapon: '单手剑', rarity: 5, hp: 13348, atk: 297, def: 807, bonus: '元素精通 +115.2', skill: '我流剑术 · 千早振 · 万叶之一刀', cons: '2命：大招领域内全队元素精通 +200', dish: '雨奇晴好', namecard: '枫原万叶 · 秋山' },
];

const elemFilter = ref('全部');
const keyword = ref('');
const selectedId = ref('hutao');
const pivot = ref('attr');

const list = computed(() =>
  AVATARS.filter((a) =>
    (elemFilter.value === '全部' || a.element === elemFilter.value) &&
    (!keyword.value || a.name.includes(keyword.value) || a.title.includes(keyword.value))
  )
);
const cur = computed(() => list.value.find((a) => a.id === selectedId.value) || list.value[0] || AVATARS[0]);
</script>

<template>
  <div class="page-container">
    <PageHeader
      icon="/assets/navigation/WikiAvatar.png"
      title="角色图鉴（开发中）"
      subtitle="检索全角色基础属性、技能倍率、命之座与培养材料"
    />

    <div class="page-header">
      <FilterChips v-model="elemFilter" :options="['全部', '火', '水', '风', '草'].map((e) => ({ value: e, label: e }))" />
      <SearchBox v-model="keyword" placeholder="搜索角色名称或称号..." />
    </div>

    <div class="split-layout">
      <aside class="card roster-list">
        <div v-if="list.length === 0" class="empty-state wiki-empty-list">
          <AppIcon name="inbox" :size="24" :stroke-width="1.5" class="empty-state-icon" />
          <small>未找到匹配的角色</small>
        </div>
        <button
          v-for="a in list"
          :key="a.id"
          type="button"
          :class="['roster-item', { active: a.id === cur.id }]"
          @click="selectedId = a.id"
        >
          <span class="avatar-circle">{{ a.name.slice(0, 1) }}</span>
          <div>
            <strong>{{ a.name }}</strong>
            <small class="page-header-subtitle">{{ a.title }} · {{ a.element }}/{{ a.weapon }}</small>
          </div>
        </button>
      </aside>

      <section class="card page-container">
        <div class="page-header">
          <div>
            <h2 class="page-header-title">{{ cur.name }} · {{ cur.title }}</h2>
            <small>{{ cur.rarity }}★ · {{ cur.element }}元素 · {{ cur.weapon }}</small>
          </div>
          <SegmentedControl
            v-model="pivot"
            :options="[
              { value: 'attr', label: '基础属性' },
              { value: 'skill', label: '技能与命座' },
              { value: 'lore', label: '档案与特色料理' },
            ]"
          />
        </div>

        <div v-if="pivot === 'attr'" class="kv-list">
          <div class="inset kv-item"><small>90级生命值</small><strong>{{ cur.hp }}</strong></div>
          <div class="inset kv-item"><small>90级攻击力</small><strong>{{ cur.atk }}</strong></div>
          <div class="inset kv-item"><small>90级防御力</small><strong>{{ cur.def }}</strong></div>
          <div class="inset kv-item"><small>突破成长</small><strong>{{ cur.bonus }}</strong></div>
        </div>
        <div v-else-if="pivot === 'skill'" class="page-container">
          <div class="inset kv-item"><small>天赋技能</small><strong>{{ cur.skill }}</strong></div>
          <div class="inset kv-item"><small>核心命座</small><strong>{{ cur.cons }}</strong></div>
        </div>
        <div v-else class="kv-list">
          <div class="inset kv-item"><small>特色料理</small><strong>{{ cur.dish }}</strong></div>
          <div class="inset kv-item"><small>专属名片</small><strong>{{ cur.namecard }}</strong></div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.wiki-empty-list {
  padding: 24px 12px;
}
</style>
