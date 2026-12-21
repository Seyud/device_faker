<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <MiuixCard class="card template-card">
    <MiuixBasicComponent :title="name" :summary="deviceSummary">
      <template #end>
        <div class="template-actions">
          <MiuixIconButton
            class="template-action"
            :title="t('templates.actions.export')"
            :aria-label="t('templates.actions.export')"
            @click="emit('export', name, template)"
          >
            <Copy :size="18" />
          </MiuixIconButton>
          <MiuixIconButton
            class="template-action"
            :title="t('common.edit')"
            :aria-label="t('common.edit')"
            @click="emit('edit', name, template)"
          >
            <PenLine :size="18" />
          </MiuixIconButton>
          <MiuixIconButton
            class="template-action danger"
            :title="t('common.delete')"
            :aria-label="t('common.delete')"
            @click="emit('delete', name)"
          >
            <Trash :size="18" />
          </MiuixIconButton>
        </div>
      </template>
    </MiuixBasicComponent>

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
  </MiuixCard>
</template>

<script setup lang="ts">
import { Copy, PenLine, Trash } from '@lucide/vue'
import { MiuixBasicComponent, MiuixCard, MiuixIconButton } from 'miuix-vue'
import { computed, toRefs } from 'vue'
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

/*
 * 原来是 `{{ template.brand }} {{ template.model }}` 的插值：null/undefined 在插值里渲染成空串，
 * 换成 summary 属性（必须是 string）后用 `?? ''` 保持同样的输出，别渲染出 "undefined"。
 */
const deviceSummary = computed(() => `${template.value.brand ?? ''} ${template.value.model ?? ''}`)
</script>

<style scoped>
/* 模板卡在网格里滚动：与 AppList 同理，不用毛玻璃（backdrop-filter 在滚动中逐帧模糊
 * 必然掉帧），miuix 卡本身是不透明表面；contain 收住重排/重绘范围。 */
.template-card {
  min-width: 0;
  position: relative;
  contain: layout style paint;
}

/* 标题 / 副标题保持旧卡的单行省略（miuix 的 center 区默认不截断）。 */
.template-card :deep(.m-basic-component__center) {
  overflow: hidden;
}

.template-card :deep(.m-basic-component__center .m-text) {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.template-actions {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  flex-shrink: 0;
}

.template-action {
  flex: 0 0 auto;
  color: var(--m-color-on-surface-variant-actions);
}

.template-action.danger {
  color: var(--m-color-error);
}

/* 详情区跟在标题行下面，左右与 miuix 行的 16px 内缩对齐。 */
.template-details {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 0 16px 16px;
}

.detail-item {
  display: flex;
  gap: 0.5rem;
  font-size: var(--m-text-body2-size);
  line-height: 1.5;
}

.detail-label {
  color: var(--m-color-on-surface-variant-summary);
  min-width: 6.5rem;
  flex-shrink: 0;
}

.detail-value {
  color: var(--m-color-on-surface-container);
  flex: 1;
  min-width: 0;
  word-break: break-all;
}

.template-meta {
  margin-top: 0.75rem;
  padding-top: 0.75rem;
  border-top: 1px solid var(--m-color-divider-line);
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.meta-item {
  display: flex;
  gap: 0.5rem;
  font-size: var(--m-text-footnote1-size);
  line-height: 1.5;
}

.meta-label {
  color: var(--m-color-on-surface-variant-summary);
  min-width: 6.5rem;
  flex-shrink: 0;
}

.meta-value {
  color: var(--m-color-on-surface-container);
  flex: 1;
  min-width: 0;
  word-break: break-word;
}

.version-code {
  color: var(--m-color-on-surface-variant-summary);
  font-size: var(--m-text-footnote2-size);
  margin-left: 0.25rem;
}

.meta-description {
  align-items: flex-start;
}
</style>
