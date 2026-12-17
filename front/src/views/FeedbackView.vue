<script setup>
import { ref, onUnmounted } from 'vue';
import PageHeader from '../components/PageHeader.vue';
import SettingRow from '../components/SettingRow.vue';
import AppIcon from '../components/AppIcon.vue';
import IconSwap from '../components/IconSwap.vue';
import { showToast } from '../stores/appStore.js';

const diagnostics = [
  { label: '应用版本', value: 'Snap Hutao 2.0.2.0-beta (Tauri v2 + Vue 3)', badge: '最新', tone: 'success' },
  { label: 'WebView2 运行时', value: '131.0.2903.86 (Evergreen)', badge: '正常', tone: 'success' },
  { label: '本地回环 (Loopback)', value: '已允许本地环回请求', badge: '已启用', tone: 'success' },
  { label: '系统代理状态', value: '直连模式 (未检测到异常代理)', badge: '正常', tone: 'accent' },
  { label: 'Snap Hutao API 服务', value: 'api.snapgenshin.com · 42ms', badge: '在线', tone: 'success' },
  { label: '米哈游官方服务', value: 'api-takumi.mihoyo.com · 36ms', badge: '在线', tone: 'success' },
];

const copied = ref(false);
let copyTimer = null;

function copyDiagnostics() {
  const text = diagnostics.map((d) => `${d.label}: ${d.value}`).join('\n');
  navigator.clipboard?.writeText(text).catch(() => {});
  copied.value = true;
  if (copyTimer) clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    copied.value = false;
    copyTimer = null;
  }, 2000);
  showToast('诊断信息已复制到剪贴板', 'success');
}

onUnmounted(() => {
  if (copyTimer) {
    clearTimeout(copyTimer);
    copyTimer = null;
  }
});
</script>

<template>
  <div class="page-container">
    <PageHeader
      icon="/assets/navigation/Feedback.png"
      title="反馈中心与环境诊断（开发中）"
      subtitle="查看运行环境、网络连通性与官方社区支持入口"
    >
      <template #actions>
        <button type="button" class="btn btn-primary has-leading-icon" @click="copyDiagnostics">
          <IconSwap :active="copied">
            <template #inactive>
              <AppIcon name="copy" :size="14" :stroke-width="2" />
            </template>
            <template #active>
              <AppIcon name="check" :size="14" :stroke-width="2" />
            </template>
          </IconSwap>
          <span>{{ copied ? '已复制诊断信息' : '复制诊断信息' }}</span>
        </button>
      </template>
    </PageHeader>

    <div class="auto-grid stagger-grid">
      <div v-for="d in diagnostics" :key="d.label" class="card">
        <div class="kv-item">
          <small>{{ d.label }}</small>
          <span :class="['badge', `badge-${d.tone}`]">{{ d.badge }}</span>
        </div>
        <strong>{{ d.value }}</strong>
      </div>
    </div>

    <div class="setting-card">
      <SettingRow icon="book-open" title="官方文档与功能指引" description="查看各模块使用说明与常见问题排查指南">
        <button type="button" class="btn btn-sm" @click="showToast('正在打开官方文档（演示）', 'info')">打开文档</button>
      </SettingRow>
      <SettingRow icon="bug" title="GitHub Issue 反馈" description="提交 Bug 报告或功能建议，附带上面的诊断信息可加速定位">
        <button type="button" class="btn btn-sm" @click="showToast('正在前往 GitHub Issues（演示）', 'info')">前往提交</button>
      </SettingRow>
    </div>
  </div>
</template>
