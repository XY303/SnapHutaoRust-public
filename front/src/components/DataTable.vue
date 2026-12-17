<script setup>
import AppIcon from './AppIcon.vue';

defineProps({
  columns: { type: Array, required: true },
  rows: { type: Array, required: true },
  emptyText: { type: String, default: '暂无数据' },
});
</script>

<template>
  <div v-if="!rows || rows.length === 0" class="card empty-state">
    <AppIcon name="inbox" :size="32" :stroke-width="1.5" class="empty-state-icon" />
    <strong>{{ emptyText }}</strong>
    <small>当前筛选条件下没有可展示的记录。</small>
  </div>
  <div v-else class="table-wrap">
    <table class="data-table">
      <thead>
        <tr>
          <th v-for="col in columns" :key="col.key">{{ col.label }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, idx) in rows" :key="idx">
          <td v-for="col in columns" :key="col.key">
            <slot :name="`cell-${col.key}`" :row="row">
              {{ row[col.key] ?? '-' }}
            </slot>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
