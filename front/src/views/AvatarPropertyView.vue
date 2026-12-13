<script setup>
import { ref, computed } from 'vue';
import { appState, showToast, formatRegionName, openUserDialog } from '../stores/appStore.js';
import { api } from '../api/index.js';
import PageHeader from '../components/PageHeader.vue';
import SegmentedControl from '../components/SegmentedControl.vue';

const activeAcc = computed(() =>
  appState.gameAccounts.find((a) => a.uid === appState.activeGameUid) || appState.gameAccounts[0] || null
);

async function onSwitchUid(uid) {
  try {
    await api.account.setActiveGameAccount(uid);
    appState.activeGameUid = uid;
    showToast(`已切换角色账号：${uid}`, 'success');
  } catch (e) {
    showToast(e.message || '切换账号失败', 'danger');
  }
}

const ROSTER = [
  { id: 'hutao', name: '胡桃', element: '火', lv: 90, cons: 1, weapon: '护摩之杖 Lv.90', talents: '10 / 10 / 9', crit: '72.4% / 238.6%', hp: '34,210', em: 215, score: 242.8 },
  { id: 'yelan', name: '夜兰', element: '水', lv: 90, cons: 2, weapon: '若水 Lv.90', talents: '6 / 9 / 10', crit: '76.1% / 214.2%', hp: '36,850', em: 42, score: 228.4 },
  { id: 'furina', name: '芙宁娜', element: '水', lv: 90, cons: 2, weapon: '静水流涌之辉 Lv.90', talents: '6 / 10 / 10', crit: '74.8% / 206.0%', hp: '40,120', em: 38, score: 235.1 },
  { id: 'kazuha', name: '枫原万叶', element: '风', lv: 90, cons: 0, weapon: '苍古自由之誓 Lv.90', talents: '6 / 9 / 9', crit: '35.2% / 92.4%', hp: '19,840', em: 968, score: 198.0 },
];

const selectedId = ref('hutao');
const detailTab = ref('stats');
const cur = computed(() => ROSTER.find((r) => r.id === selectedId.value) || ROSTER[0]);
</script>

<template>
  <div class="page-container">
    <PageHeader
      icon="/assets/navigation/AvatarProperty.png"
      title="我的角色（开发中）"
      :subtitle="activeAcc ? `当前账号：${activeAcc.name} (${activeAcc.uid} · ${formatRegionName(activeAcc.region)})` : '未登录账号，请先选择或添加米哈游账号'"
    >
      <template #actions>
        <select
          v-if="appState.gameAccounts.length"
          :value="appState.activeGameUid"
          class="select"
          @change="onSwitchUid($event.target.value)"
        >
          <option v-for="acc in appState.gameAccounts" :key="acc.uid" :value="acc.uid">
            {{ acc.name }} ({{ acc.uid }} · {{ acc.server || formatRegionName(acc.region) }})
          </option>
        </select>
        <button type="button" class="btn" @click="openUserDialog($event)">账号管理</button>
        <button type="button" class="btn" @click="showToast('已从米游社同步最新角色展柜', 'success')">刷新角色数据</button>
      </template>
    </PageHeader>

    <div class="split-layout">
      <aside class="card roster-list">
        <button
          v-for="r in ROSTER"
          :key="r.id"
          type="button"
          :class="['roster-item', { active: r.id === cur.id }]"
          @click="selectedId = r.id"
        >
          <span class="avatar-circle">{{ r.name.slice(0, 1) }}</span>
          <div>
            <strong>{{ r.name }} · {{ r.cons }}命</strong>
            <small class="page-header-subtitle">Lv.{{ r.lv }} · {{ r.element }}元素</small>
          </div>
        </button>
      </aside>

      <section class="card page-container">
        <div class="page-header">
          <div>
            <h2 class="page-header-title">{{ cur.name }} (Lv.{{ cur.lv }})</h2>
            <small>{{ cur.weapon }} · 天赋 {{ cur.talents }}</small>
          </div>
          <SegmentedControl
            v-model="detailTab"
            :options="[
              { value: 'stats', label: '面板属性' },
              { value: 'artifacts', label: '圣遗物评分' },
            ]"
          />
        </div>

        <div v-if="detailTab === 'stats'" class="kv-list">
          <div class="inset kv-item"><small>生命值上限</small><strong>{{ cur.hp }}</strong></div>
          <div class="inset kv-item"><small>暴击率 / 暴击伤害</small><strong>{{ cur.crit }}</strong></div>
          <div class="inset kv-item"><small>元素精通</small><strong>{{ cur.em }}</strong></div>
          <div class="inset kv-item"><small>命之座</small><strong>{{ cur.cons }} 命</strong></div>
        </div>

        <div v-else class="page-container">
          <div class="inset kv-item">
            <strong>圣遗物总评分 (炽烈的炎之魔女 ×4)</strong>
            <span class="badge badge-5">{{ cur.score }} 分 · ACE</span>
          </div>
          <div
            v-for="part in ['生之花 · 46.8 分', '死之羽 · 49.2 分', '时之沙 · 44.5 分', '空之杯 · 51.0 分', '理之冠 · 51.3 分']"
            :key="part"
            class="inset kv-item"
          >
            <span>{{ part }}</span>
            <small>双暴 / 生命% / 精通</small>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>
