<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="template-list">
    <TemplateCard
      v-for="entry in entries"
      :key="entry.name"
      :name="entry.name"
      :template="entry.template"
      @export="emit('export', entry.name, entry.template)"
      @edit="emit('edit', entry.name, entry.template)"
      @delete="emit('delete', entry.name)"
    />

    <div v-if="entries.length === 0" class="empty-state">
      <FileText :size="56" class="empty-icon" />
      <p class="empty-text">{{ emptyText }}</p>
      <p v-if="isSearching" class="empty-hint">{{ t('templates.search.no_results') }}</p>
      <p v-else class="empty-hint">{{ t('templates.empty.hint') }}</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { FileText } from '@lucide/vue'
import TemplateCard from './TemplateCard.vue'
import { useI18n } from '../../utils/i18n'
import type { Template } from '../../types'

interface TemplateListEntry {
  name: string
  template: Template
}

const props = defineProps<{ entries: TemplateListEntry[]; isSearching?: boolean }>()
const emit = defineEmits<{
  export: [string, Template]
  edit: [string, Template]
  delete: [string]
}>()

const { t } = useI18n()

const entries = computed(() => props.entries)

const emptyText = computed(() => {
  if (props.isSearching && props.entries.length === 0) {
    return t('templates.search.no_results')
  }
  return t('templates.empty.title')
})
</script>

<style scoped>
.template-list {
  /*
   * 宽屏自动分列：模板卡比较矮，单卡最窄 20rem，内容列 960px 时两到三列。
   * min(100%, 20rem) 保证极窄容器不溢出。
   */
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 20rem), 1fr));
  align-items: start;
  gap: 1rem;
  box-sizing: border-box;
}

.empty-state {
  border-radius: var(--radius-lg);
  background: var(--card-bg);
  border: 1px solid var(--border);
}
</style>
