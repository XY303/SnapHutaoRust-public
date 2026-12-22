<script setup>
import { ref, onMounted, onActivated, watch, nextTick } from 'vue';
import { useRoute } from 'vue-router';
import { appState, showToast } from '../stores/appStore.js';
import { api } from '../api/index.js';
import { clearFrontendImageCache } from '../utils/imageCache.js';
import PageHeader from '../components/PageHeader.vue';
import SettingRow from '../components/SettingRow.vue';
import SettingExpander from '../components/SettingExpander.vue';
import ToggleSwitch from '../components/ToggleSwitch.vue';
import AppIcon from '../components/AppIcon.vue';

const route = useRoute();
const homeCardsExpander = ref(null);
const cacheBytes = ref(0);
const clearingCache = ref(false);

function formatCacheSize(bytes) {
  if (!bytes || bytes <= 0) return '0 KB';
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

async function refreshCacheStats() {
  try {
    const stats = await api.app.getCacheStats();
    cacheBytes.value = Number(stats?.totalBytes || 0);
  } catch (_) {}
}

async function onClearCache() {
  if (clearingCache.value) return;
  clearingCache.value = true;
  try {
    const stats = await api.app.clearCache();
    clearFrontendImageCache();
    cacheBytes.value = Number(stats?.totalBytes || 0);
    showToast('本地图像、动态背景与元数据缓存已清理，下次访问将重新拉取', 'success');
  } catch (err) {
    showToast(err?.message || '清理缓存失败', 'error');
  } finally {
    clearingCache.value = false;
  }
}

async function focusRequestedSection() {
  if (route.query.section !== 'home-cards') return;
  await nextTick();
  homeCardsExpander.value?.expand();
  setTimeout(() => {
    homeCardsExpander.value?.el?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }, 140);
}

async function syncSettingsToBackend(patch) {
  try {
    const cur = await api.settings.get();
    await api.settings.update({ ...cur, ...patch });
  } catch (_) {}
}

onMounted(async () => {
  focusRequestedSection();
  refreshCacheStats();
  try {
    const cfg = await api.settings.get();
    if (typeof cfg?.elevateOnStartup === 'boolean') {
      appState.settings.elevateOnStartup = cfg.elevateOnStartup;
    }
  } catch (_) {}
});

onActivated(() => {
  focusRequestedSection();
  refreshCacheStats();
});
watch(() => [route.query.section, route.query.t], focusRequestedSection);

async function onToggleElevateOnStartup(enabled) {
  await syncSettingsToBackend({ elevateOnStartup: Boolean(enabled) });
  showToast(
    enabled ? '已开启启动时提升权限，下次启动生效' : '已关闭启动时提升权限',
    'success',
  );
}

function moveCardUp(idx) {
  if (idx <= 0) return;
  const arr = appState.homeCards;
  if (arr[idx]?.locked || arr[idx - 1]?.locked) return;
  [arr[idx - 1], arr[idx]] = [arr[idx], arr[idx - 1]];
}
</script>

<template>
  <div class="page-container">
    <PageHeader title="设置" subtitle="应用更新、外观材质、数据缓存、首页卡片与网络模式配置" />

    <div class="setting-card">
      <SettingRow icon="refresh" title="自动检查应用更新" description="当前版本：0.0.1-Alpha">
        <ToggleSwitch v-model="appState.settings.autoCheckUpdate" />
      </SettingRow>
      <SettingRow
        icon="shield"
        title="启动时提升权限"
        description="启动应用时自动请求管理员权限（UAC），下次启动生效"
      >
        <ToggleSwitch
          v-model="appState.settings.elevateOnStartup"
          @update:model-value="onToggleElevateOnStartup"
        />
      </SettingRow>
      <SettingRow icon="palette" title="界面主题 (Appearance)" description="切换暗色模式或亮色模式，实时生效">
        <select v-model="appState.theme" class="select" @change="showToast('界面主题已更新', 'success')">
          <option value="dark">暗色主题 (Dark)</option>
          <option value="light">亮色主题 (Light)</option>
        </select>
      </SettingRow>
      <SettingRow icon="layers" title="窗口背景材质" description="控制 Mica / Acrylic / Liquid Glass 视觉材质">
        <select
          v-model="appState.settings.material"
          class="select"
          @change="showToast(`已切换材质：${appState.settings.material}`, 'info')"
        >
          <option v-for="m in ['Acrylic', 'Mica', 'MicaAlt', 'LiquidGlass']" :key="m" :value="m">{{ m }}</option>
        </select>
      </SettingRow>
      <SettingRow icon="bell" title="通知弹窗位置" description="智能模式会在主页停靠左上角、其他页面停靠右下角，自动避让操作按钮">
        <select
          v-model="appState.settings.notificationPosition"
          class="select"
          @change="
            syncSettingsToBackend({ notificationPosition: appState.settings.notificationPosition });
            showToast('通知显示位置已更新', 'success');
          "
        >
          <option value="smart">智能（自动避让按钮）</option>
          <option value="top-right">右上角</option>
          <option value="top-left">左上角</option>
          <option value="bottom-right">右下角</option>
          <option value="bottom-left">左下角</option>
        </select>
      </SettingRow>
      <SettingRow icon="globe" title="游戏公告区服" description="切换主页游戏公告拉取的区服来源">
        <select
          v-model="appState.settings.announcementServer"
          class="select"
          @change="
            syncSettingsToBackend({ game: { announcementRegion: appState.settings.announcementServer } });
            showToast('公告区服已切换，返回主页生效', 'success');
          "
        >
          <option value="cn_gf01">天空岛 (国服官服)</option>
          <option value="cn_qd01">世界树 (国服 B服)</option>
          <option value="os_asia">Asia (亚服)</option>
          <option value="os_usa">America (美服)</option>
          <option value="os_euro">Europe (欧服)</option>
          <option value="os_cht">TW/HK/MO (港澳台)</option>
        </select>
      </SettingRow>
      <SettingRow
        icon="folder"
        title="数据目录与静态资源缓存"
        :description="`当前占用：${formatCacheSize(cacheBytes)} · 包含动态背景视频`"
      >
        <button type="button" class="btn btn-sm" :disabled="clearingCache" @click="onClearCache">
          {{ clearingCache ? '清理中...' : '清理缓存' }}
        </button>
      </SettingRow>
    </div>

    <SettingExpander
      ref="homeCardsExpander"
      icon="home"
      title="首页卡片显隐与排序"
      description="勾选要在主页右侧展示的功能卡片并调整显示顺序（启动游戏固定在右下角且强制开启）"
    >
      <SettingRow
        v-for="(card, idx) in appState.homeCards"
        :key="card.id"
        :title="card.title"
        :description="card.locked ? '固定右下角 · 强制开启' : `右侧排序位置 #${idx + 1}`"
      >
        <div class="chip-group">
          <span v-if="card.locked" class="badge badge-accent">固定右下角</span>
          <button
            v-else
            type="button"
            class="btn btn-sm"
            :disabled="idx === 0"
            aria-label="上移"
            title="上移"
            @click="moveCardUp(idx)"
          >
            <AppIcon name="arrow-up" :size="14" :stroke-width="2" />
          </button>
          <ToggleSwitch v-model="card.visible" :disabled="Boolean(card.locked)" />
        </div>
      </SettingRow>
    </SettingExpander>

    <SettingExpander
      icon="network"
      title="祈愿 UIGF 与网络模式"
      description="配置 UIGF 规范版本与服务器域名模式"
    >
      <SettingRow title="UIGF 导出规范版本" description="控制祈愿记录导入导出格式">
        <select v-model="appState.settings.uigfVersion" class="select">
          <option value="UIGF v4.0">UIGF v4.0</option>
          <option value="UIGF v3.0">UIGF v3.0</option>
        </select>
      </SettingRow>
      <SettingRow title="网络域名模式 (ServerDomainService)" description="切换官方直连或镜像加速节点">
        <select
          v-model="appState.settings.domainMode"
          class="select"
          @change="showToast(`网络模式已切换为：${appState.settings.domainMode}`, 'info')"
        >
          <option v-for="d in ['默认直连', '镜像节点 A', '自定义反代']" :key="d" :value="d">{{ d }}</option>
        </select>
      </SettingRow>
    </SettingExpander>
  </div>
</template>
