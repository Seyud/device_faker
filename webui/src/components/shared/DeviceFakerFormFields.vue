<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="form-fields">
    <div class="form-row">
      <MiuixInput v-model="formData.manufacturer" :label="t('templates.fields.manufacturer')" />
      <MiuixInput v-model="formData.brand" :label="t('templates.fields.brand')" />
    </div>

    <MiuixInput v-model="formData.model" :label="t('templates.fields.model')" />
    <MiuixInput v-model="formData.device" :label="t('templates.fields.device')" />
    <MiuixInput v-model="formData.product" :label="t('templates.fields.product')" />
    <MiuixInput v-model="formData.name" :label="t('templates.fields.name_field')" />
    <MiuixInput v-model="formData.marketname" :label="t('templates.fields.market_name')" />

    <MiuixInput
      v-model="formData.fingerprint"
      class="fingerprint-field"
      :single-line="false"
      :label="t('templates.fields.fingerprint')"
    />

    <MiuixInput v-model="formData.hardware" :label="t('templates.fields.hardware')" />
    <MiuixInput v-model="formData.board" :label="t('templates.fields.board')" />
    <MiuixInput v-model="formData.soc_model" :label="t('templates.fields.soc_model')" />

    <FormSection :title="t('templates.fields.system')">
      <MiuixInput v-model="formData.build_id" :label="t('templates.fields.build_id')" />
      <MiuixInput v-model="formData.display_id" :label="t('templates.fields.display_id')" />
      <MiuixInput v-model="formData.incremental" :label="t('templates.fields.incremental')" />
      <MiuixInput v-model="formData.security_patch" :label="t('templates.fields.security_patch')" />
      <MiuixInput
        v-model="formData.android_version"
        :label="t('templates.fields.android_version')"
      />
      <MiuixNumberField v-model="formData.sdk_int" :label="t('templates.fields.sdk_int')" />
      <MiuixNumberField
        v-model="formData.dpi"
        :min="120"
        :max="640"
        :label="t('templates.fields.dpi')"
      />
      <MiuixInput
        v-model="formData.characteristics"
        :label="t('templates.fields.characteristics')"
      />
    </FormSection>

    <MiuixArrowPreference
      :title="t('templates.fields.companion_resetprop')"
      :summary="companionResetpropSummary"
      @click="resetpropDialogVisible = true"
    />

    <FormSection :title="t('templates.fields.custom_props')">
      <div v-if="formData.customProps.length === 0" class="custom-props-empty">
        {{ t('templates.customProps.empty') }}
      </div>

      <div v-for="(entry, index) in formData.customProps" :key="index" class="custom-prop-entry">
        <div class="custom-prop-row">
          <MiuixInput
            v-model="entry.key"
            :placeholder="t('templates.placeholders.custom_prop_key')"
          />
          <span class="custom-prop-separator">=</span>
          <MiuixInput
            v-model="entry.value"
            :disabled="isSpecialValue(entry.value)"
            :placeholder="t('templates.placeholders.custom_prop_value')"
          />
        </div>
        <div class="custom-prop-actions">
          <MiuixIconButton @click="removeCustomProp(index)">
            <Trash :size="16" />
          </MiuixIconButton>
          <MiuixIconButton
            :hold-down="isSpecialValue(entry.value)"
            @click="openSpecialSheet(index)"
          >
            <ChevronDown :size="16" />
          </MiuixIconButton>
        </div>
      </div>

      <MiuixButton class="custom-prop-add" @click="addCustomProp">
        <Plus :size="16" />
        {{ t('templates.customProps.add') }}
      </MiuixButton>
    </FormSection>

    <slot name="packages" />
  </div>

  <AppDialog
    v-model="resetpropDialogVisible"
    :title="t('templates.fields.companion_resetprop')"
    @close="resetpropDialogVisible = false"
  >
    <div class="select-options">
      <MiuixRadioButtonPreference
        v-for="option in resetpropOptions"
        :key="String(option.value)"
        :model-value="formData.companion_resetprop === option.value"
        :title="option.text"
        @select="onResetpropSelect(option.value)"
      />
    </div>
    <div class="dialog-footer">
      <MiuixButton @click="resetpropDialogVisible = false">{{ t('common.cancel') }}</MiuixButton>
    </div>
  </AppDialog>

  <MiuixBottomSheet v-model="specialSheetVisible" :title="t('templates.fields.custom_props')">
    <MiuixBasicComponent
      v-for="action in specialActions"
      :key="action.name"
      :title="action.text"
      :disabled="action.disabled"
      clickable
      @click="onSpecialSelect(action)"
    />
  </MiuixBottomSheet>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  MiuixArrowPreference,
  MiuixBasicComponent,
  MiuixBottomSheet,
  MiuixButton,
  MiuixIconButton,
  MiuixInput,
  MiuixRadioButtonPreference,
} from 'miuix-vue'
import AppDialog from './AppDialog.vue'
import { ChevronDown, Plus, Trash } from '@lucide/vue'
import { useI18n } from '../../utils/i18n'
import { useDeviceFakerFormField } from '../../composables/useDeviceFakerForm'
import FormSection from './FormSection.vue'
import MiuixNumberField from './MiuixNumberField.vue'

const formData = useDeviceFakerFormField()

const { t } = useI18n()

const SPECIAL_PROP_VALUES = ['__EMPTY__', '__DELETE__']

function isSpecialValue(value: string): boolean {
  return SPECIAL_PROP_VALUES.includes(value)
}

function addCustomProp() {
  formData.value.customProps.push({ key: '', value: '' })
}

function removeCustomProp(index: number) {
  formData.value.customProps.splice(index, 1)
}

function applySpecialValue(index: number, command: string) {
  const entry = formData.value.customProps[index]
  if (!entry) return
  // 恢复手动输入时清空旧的特殊值；其余命令直接写入字面量
  entry.value = command === '__CUSTOM__' ? '' : command
}

const resetpropDialogVisible = ref(false)
const resetpropOptions = computed(() => [
  { text: t('common.enabled'), value: true },
  { text: t('common.disabled'), value: false },
])
const companionResetpropSummary = computed(() => {
  const value = formData.value.companion_resetprop
  if (value === true) return t('common.enabled')
  if (value === false) return t('common.disabled')
  return `${t('common.default')} (${t('common.disabled')})`
})

function onResetpropSelect(value: boolean) {
  formData.value.companion_resetprop = value
  resetpropDialogVisible.value = false
}

const specialSheetVisible = ref(false)
const activePropIndex = ref(-1)
const specialActions = computed(() => [
  { name: '__EMPTY__', text: t('templates.customProps.set_empty'), disabled: false },
  { name: '__DELETE__', text: t('templates.customProps.set_delete'), disabled: false },
  {
    name: '__CUSTOM__',
    text: t('templates.customProps.manual'),
    disabled: !isSpecialValue(formData.value.customProps[activePropIndex.value]?.value ?? ''),
  },
])

function openSpecialSheet(index: number) {
  activePropIndex.value = index
  specialSheetVisible.value = true
}

function onSpecialSelect(action: { name: string; disabled?: boolean }) {
  if (action.disabled) return
  applySpecialValue(activePropIndex.value, action.name)
  specialSheetVisible.value = false
}
</script>

<style scoped>
.form-fields {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.form-row {
  display: flex;
  gap: 0.75rem;
}

.form-row > * {
  flex: 1;
  min-width: 0;
}

/* miuix 的多行输入框写死 rows=1，高度自己给 */
.fingerprint-field :deep(.m-input__field) {
  min-height: 4.5rem;
}

.custom-props-empty {
  color: var(--text-secondary, #909399);
  font-size: 0.875rem;
  padding: 0.25rem 0 0.75rem;
}

.custom-prop-entry {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  margin-bottom: 0.75rem;
}

.custom-prop-row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.custom-prop-row > * {
  flex: 1;
  min-width: 0;
}

.custom-prop-separator {
  flex: 0 0 auto;
  color: var(--text-secondary, #909399);
  font-weight: 600;
  user-select: none;
}

.custom-prop-actions {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.custom-prop-add {
  width: 100%;
  margin-top: 0.25rem;
}

.select-options {
  display: flex;
  flex-direction: column;
  max-height: min(56vh, 26rem);
  overflow-y: auto;
}
</style>
