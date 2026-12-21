<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="template-list card-grid">
    <TemplateCard
      v-for="entry in entries"
      :key="entry.name"
      :name="entry.name"
      :template="entry.template"
      @export="emit('export', entry.name, entry.template)"
      @edit="emit('edit', entry.name, entry.template)"
      @delete="emit('delete', entry.name)"
    />

    <MiuixBasicComponent
      v-if="entries.length === 0"
      class="template-empty"
      :title="emptyText"
      :summary="emptyHint"
    >
      <template #start>
        <FileText :size="24" />
      </template>
    </MiuixBasicComponent>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { FileText } from '@lucide/vue'
import { MiuixBasicComponent } from 'miuix-vue'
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

const emptyHint = computed(() =>
  props.isSearching ? t('templates.search.no_results') : t('templates.empty.hint')
)
</script>

<style scoped>
.template-list {
  /*
   * 宽屏自动分列：模板卡比较矮，单卡最窄 20rem，内容列 960px 时两到三列。
   * min(100%, 20rem) 保证极窄容器不溢出。两侧内缩与沟槽由 .card-grid 统一给 12px。
   */
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 20rem), 1fr));
  align-items: start;
}

/* 空态是裸行（不套卡片），在网格里占满整行。 */
.template-empty {
  grid-column: 1 / -1;
}
</style>
