<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="template-card surface-card">
    <div class="template-header">
      <div class="template-info">
        <h3 class="template-name">{{ name }}</h3>
        <p class="template-device">{{ template.brand }} {{ template.model }}</p>
      </div>
      <div class="template-actions">
        <button
          class="icon-btn"
          type="button"
          :title="t('templates.actions.export')"
          :aria-label="t('templates.actions.export')"
          @click="emit('export', name, template)"
        >
          <Copy :size="18" />
        </button>
        <button
          class="icon-btn"
          type="button"
          :title="t('common.edit')"
          :aria-label="t('common.edit')"
          @click="emit('edit', name, template)"
        >
          <PenLine :size="18" />
        </button>
        <button
          class="icon-btn danger"
          type="button"
          :title="t('common.delete')"
          :aria-label="t('common.delete')"
          @click="emit('delete', name)"
        >
          <Trash :size="18" />
        </button>
      </div>
    </div>

    <div class="template-details">
      <div class="detail-item">
        <span class="detail-label">{{ t('templates.fields.manufacturer') }}:</span>
        <span class="detail-value">{{ template.manufacturer }}</span>
      </div>
      <div class="detail-item">
        <span class="detail-label">{{ t('templates.fields.device') }}:</span>
        <span class="detail-value">{{ template.device }}</span>
      </div>
      <div class="detail-item">
        <span class="detail-label">{{ t('templates.fields.model') }}:</span>
        <span class="detail-value">{{ template.model }}</span>
      </div>
      <div v-if="template.build_id" class="detail-item">
        <span class="detail-label">{{ t('templates.fields.build_id') }}:</span>
        <span class="detail-value">{{ template.build_id }}</span>
      </div>
      <div v-if="template.characteristics" class="detail-item">
        <span class="detail-label">{{ t('templates.fields.characteristics') }}:</span>
        <span class="detail-value">{{ template.characteristics }}</span>
      </div>
      <div v-if="template.force_denylist_unmount !== undefined" class="detail-item">
        <span class="detail-label">{{ t('templates.fields.force_denylist_unmount') }}:</span>
        <span class="detail-value">
          {{ template.force_denylist_unmount ? t('common.enabled') : t('common.disabled') }}
        </span>
      </div>
      <div v-if="template.companion_resetprop" class="detail-item">
        <span class="detail-label">{{ t('templates.fields.companion_resetprop') }}:</span>
        <span class="detail-value">{{ t('common.enabled') }}</span>
      </div>
      <div v-if="template.packages && template.packages.length > 0" class="detail-item">
        <span class="detail-label">{{ t('templates.labels.packages') }}:</span>
        <span class="detail-value"
          >{{ template.packages.length }} {{ t('templates.labels.count_suffix') }}</span
        >
      </div>

      <div
        v-if="template.version || template.version_code || template.author || template.description"
        class="template-meta"
      >
        <p v-if="template.version || template.version_code" class="meta-item">
          <span class="meta-label">{{ t('templates.labels.version') }}:</span>
          <span class="meta-value"
            >{{ template.version || '' }}
            <span v-if="template.version_code" class="version-code"
              >({{ template.version_code }})</span
            >
          </span>
        </p>
        <p v-if="template.author" class="meta-item">
          <span class="meta-label">{{ t('templates.labels.author') }}:</span>
          <span class="meta-value">{{ template.author }}</span>
        </p>
        <p v-if="template.description" class="meta-item meta-description">
          <span class="meta-label">{{ t('templates.labels.description') }}:</span>
          <span class="meta-value">{{ template.description }}</span>
        </p>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { Copy, PenLine, Trash } from '@lucide/vue'
import { toRefs } from 'vue'
import { useI18n } from '../../utils/i18n'
import type { Template } from '../../types'

const props = defineProps<{ name: string; template: Template }>()
const { name, template } = toRefs(props)
const emit = defineEmits<{
  export: [string, Template]
  edit: [string, Template]
  delete: [string]
}>()

const { t } = useI18n()
</script>

<style scoped>
/* 模板卡在网格里滚动：与 AppList 同理，不用 .glass-effect（backdrop-filter
 * 在滚动中逐帧模糊必然掉帧），改用不透明的 .surface-card。 */
.template-card {
  padding: 1.125rem 1.25rem;
  border-radius: var(--radius-lg);
  width: 100%;
  min-width: 0;
  box-sizing: border-box;
  position: relative;
  contain: layout style paint;
}

.template-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  margin-bottom: 1rem;
  width: 100%;
  box-sizing: border-box;
}

.template-info {
  flex: 1;
  min-width: 0;
  overflow: hidden;
}

.template-name {
  font-size: 1.125rem;
  font-weight: 600;
  color: var(--text);
  margin-bottom: 0.25rem;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  width: 100%;
}

.template-device {
  font-size: 0.875rem;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  width: 100%;
}

.template-actions {
  display: flex;
  gap: 0.5rem;
  flex-shrink: 0;
  min-width: fit-content;
}

.icon-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  background: var(--surface-muted);
  border: none;
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  cursor: pointer;
  transition:
    background-color 0.2s ease,
    color 0.2s ease,
    transform 0.2s ease;
  -webkit-tap-highlight-color: transparent;
  user-select: none;
  -webkit-user-select: none;
}

.icon-btn:active {
  background: var(--primary);
  color: white;
  transform: scale(0.95);
}

.icon-btn.danger:active {
  background: var(--danger);
}

.template-details {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
}

.detail-item {
  display: flex;
  gap: 0.5rem;
  font-size: 0.875rem;
  line-height: 1.5;
}

.detail-label {
  color: var(--text-secondary);
  min-width: 6.5rem;
  flex-shrink: 0;
}

.detail-value {
  color: var(--text);
  flex: 1;
  min-width: 0;
  word-break: break-all;
}

.template-meta {
  margin-top: 0.75rem;
  padding-top: 0.75rem;
  border-top: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.meta-item {
  display: flex;
  gap: 0.5rem;
  font-size: 0.8125rem;
  line-height: 1.5;
}

.meta-label {
  color: var(--text-secondary);
  min-width: 6.5rem;
  flex-shrink: 0;
}

.meta-value {
  color: var(--text);
  flex: 1;
  min-width: 0;
  word-break: break-word;
}

.version-code {
  color: var(--text-secondary);
  font-size: 0.75rem;
  margin-left: 0.25rem;
}

.meta-description {
  align-items: flex-start;
}
</style>
