<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <AppDialog
    v-model="visible"
    :title="isEditing ? t('templates.dialog.edit_title') : t('templates.dialog.new_title')"
    :close-on-click-modal="false"
  >
    <MiuixIconButton class="dialog-close" @click="visible = false">
      <X :size="18" />
    </MiuixIconButton>

    <div class="template-form">
      <MiuixInput
        v-model="templateNameInput"
        class="form-item-wide"
        :label="t('templates.fields.name')"
      />

      <DeviceFakerFormFields>
        <template #packages>
          <div class="form-item-wide">
            <MiuixText type="body2" class="packages-label">
              {{ t('templates.fields.packages') }}
            </MiuixText>
            <div class="package-manager">
              <div :class="['package-input-wrapper', { 'stacked-layout': locale === 'en' }]">
                <!--
                  包名输入要保留回车添加，MiuixInput 的 attrs / 监听落不到内部 input 上，
                  这里用 miuix 的类名自己搭一个同形的原生输入框。
                -->
                <div class="m-input package-autocomplete">
                  <span class="m-input__content">
                    <input
                      class="m-input__field"
                      type="text"
                      :value="packageInput"
                      :placeholder="t('templates.placeholders.packages')"
                      @input="onPackageFieldInput"
                      @keyup.enter="addPackage"
                    />
                  </span>
                </div>
                <MiuixBottomSheet v-model="suggestVisible">
                  <div class="package-suggestions">
                    <div
                      v-for="item in suggestions"
                      :key="item.packageName"
                      class="package-suggestion"
                      @click="pickPackage(item)"
                    >
                      <div class="app-info">
                        <div class="app-name">{{ item.appName }}</div>
                        <div class="package-name">{{ item.packageName }}</div>
                      </div>
                    </div>
                  </div>
                </MiuixBottomSheet>
                <MiuixButton type="primary" :disabled="!packageInput" @click="addPackage">
                  {{ t('templates.actions.add') }}
                </MiuixButton>
              </div>

              <div v-if="formData.packages.length > 0" class="package-list">
                <div v-for="(pkg, index) in formData.packages" :key="pkg" class="package-item">
                  <div class="package-info">
                    <span class="package-name-text">{{ pkg }}</span>
                    <span v-if="getAppName(pkg)" class="app-name-text">{{ getAppName(pkg) }}</span>
                  </div>
                  <MiuixIconButton
                    class="package-remove-btn btn-danger"
                    @click="removePackage(index)"
                  >
                    <X :size="16" />
                  </MiuixIconButton>
                </div>
              </div>
              <div v-else class="package-list-empty">{{ t('templates.empty.packages') }}</div>
            </div>
          </div>
        </template>
      </DeviceFakerFormFields>
    </div>

    <div class="dialog-footer">
      <MiuixButton @click="visible = false">{{ t('common.cancel') }}</MiuixButton>
      <MiuixButton type="primary" @click="saveTemplate">{{ t('common.save') }}</MiuixButton>
    </div>
  </AppDialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { X } from '@lucide/vue'
import { MiuixBottomSheet, MiuixButton, MiuixIconButton, MiuixInput, MiuixText } from 'miuix-vue'
import AppDialog from '../shared/AppDialog.vue'
import { useConfigStore } from '../../stores/config'
import { useAppsStore } from '../../stores/apps'
import { useI18n } from '../../utils/i18n'
import { confirmDialog } from '../../utils/dialog'
import { toast } from 'kernelsu-alt'
import type { Template } from '../../types'
import { provideDeviceFakerForm } from '../../composables/useDeviceFakerForm'
import DeviceFakerFormFields from '../shared/DeviceFakerFormFields.vue'

const props = defineProps<{
  modelValue: boolean
  isEditing: boolean
  locale: string
  templateName?: string | null
  templateData?: Template | null
}>()

const emit = defineEmits<{ 'update:modelValue': [boolean]; saved: [string] }>()

const { t } = useI18n()
const configStore = useConfigStore()
const appsStore = useAppsStore()

const installedApps = computed(() => appsStore.installedApps)
const visible = computed({
  get: () => props.modelValue,
  set: (val: boolean) => emit('update:modelValue', val),
})

const packageInput = ref('')
const templateNameInput = ref('')

const { formData, resetForm, fillFromTemplate, toTemplate } = provideDeviceFakerForm()

const suggestions = ref<Array<{ value: string; appName: string; packageName: string }>>([])
const suggestVisible = ref(false)

function onPackageInput(value: string) {
  const query = value.trim().toLowerCase()
  if (!query) {
    suggestions.value = []
    suggestVisible.value = false
    return
  }

  suggestions.value = installedApps.value
    .filter(
      (app) =>
        app.packageName.toLowerCase().includes(query) || app.appName.toLowerCase().includes(query)
    )
    .map((app) => ({ value: app.packageName, appName: app.appName, packageName: app.packageName }))
  suggestVisible.value = suggestions.value.length > 0
}

// 原生输入框没有 update:model-value，手动把值写回 ref 再走原来的建议逻辑
function onPackageFieldInput(event: Event) {
  const value = (event.target as HTMLInputElement).value
  packageInput.value = value
  onPackageInput(value)
}

function pickPackage(item: { value: string }) {
  packageInput.value = item.value
  suggestVisible.value = false
}

async function addPackage() {
  const pkgName = packageInput.value.trim()
  if (!pkgName) return

  if (formData.value.packages.includes(pkgName)) {
    toast(t('templates.messages.pkg_exists'))
    return
  }

  formData.value.packages.push(pkgName)
  packageInput.value = ''
}

function removePackage(index: number) {
  formData.value.packages.splice(index, 1)
}

function getAppName(packageName: string): string {
  const app = installedApps.value.find((a) => a.packageName === packageName)
  return app ? app.appName : ''
}

async function confirmRenameOverwrite(oldName: string, newName: string) {
  await confirmDialog(
    t('templates.dialog.rename_overwrite_confirm', { oldName, newName }),
    t('templates.dialog.rename_overwrite_title'),
    {
      confirmButtonText: t('common.confirm'),
      cancelButtonText: t('common.cancel'),
    }
  )
}

async function saveTemplate() {
  const name = templateNameInput.value.trim()

  if (!name) {
    toast(t('templates.messages.name_required'))
    return
  }

  templateNameInput.value = name

  const originalTemplateName = props.templateName?.trim() || ''
  const isRenaming =
    props.isEditing && originalTemplateName.length > 0 && originalTemplateName !== name
  let overwriteRenameTarget = false

  const template = toTemplate(props.templateData || undefined)

  try {
    if (isRenaming && Object.prototype.hasOwnProperty.call(configStore.getTemplates(), name)) {
      await confirmRenameOverwrite(originalTemplateName, name)
      overwriteRenameTarget = true
    }

    if (isRenaming) {
      configStore.renameTemplate(originalTemplateName, name, template, {
        overwrite: overwriteRenameTarget,
      })
    } else {
      configStore.setTemplate(name, template, { replace: true })
    }

    await configStore.saveConfig()
    toast(t('templates.messages.saved'))
    emit('saved', name)
    visible.value = false
  } catch (e) {
    if (e === 'cancel') {
      return
    }

    console.error('Save template failed:', e)
    const errorMessage = e instanceof Error ? e.message : String(e)
    toast(`${t('common.failed')}: ${errorMessage}`)
  }
}

watch(
  () => [props.modelValue, props.isEditing, props.templateName, props.templateData],
  ([dialogVisible, editing]) => {
    if (!dialogVisible) return

    packageInput.value = ''
    if (editing) {
      fillFromTemplate(props.templateData!)
      templateNameInput.value = props.templateName || ''
    } else {
      resetForm()
      templateNameInput.value = ''
    }
  },
  { immediate: true }
)
</script>

<style scoped>
.template-form {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.packages-label {
  display: block;
  margin-bottom: 0.5rem;
  color: var(--m-color-on-surface-secondary);
}

.package-manager {
  display: flex;
  flex-direction: column;
  gap: 1rem;
}

.package-input-wrapper {
  display: flex;
  gap: 0.5rem;
  align-items: center;
}

.package-input-wrapper.stacked-layout {
  flex-direction: column;
}

.package-autocomplete {
  flex: 1 1 auto;
  min-width: 0;
  width: 100%;
}

/* MiuixInput 的聚焦描边是内联样式驱动的，原生搭的这份补一条静态的 */
.package-input-wrapper .m-input:focus-within {
  box-shadow: inset 0 0 0 2px var(--m-color-primary);
}

.package-input-wrapper .m-input__field {
  padding: 0.5rem 1rem;
}

.package-input-wrapper .m-button {
  flex-shrink: 0;
}

.package-input-wrapper.stacked-layout .m-button {
  width: 100%;
}

.package-suggestions {
  padding-bottom: 1rem;
}

.package-suggestion {
  padding: 0.25rem 0;
}

.app-info {
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
}

.app-name {
  font-size: 0.875rem;
  color: var(--text);
}

.package-name {
  font-size: 0.75rem;
  color: var(--text-secondary);
  font-family: monospace;
}

.package-remove-btn {
  flex-shrink: 0;
  --m-icon-button-min-width: 2rem;
  --m-icon-button-min-height: 2rem;
  background: var(--m-color-error);
  color: var(--m-color-on-error);
}

.package-list {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 0.75rem;
  background: var(--background);
  border-radius: 0.5rem;
  max-height: 300px;
  overflow-y: auto;
  scrollbar-width: none;
  -ms-overflow-style: none;
}

.package-list::-webkit-scrollbar {
  display: none;
}

.package-list-empty {
  padding: 1.5rem;
  text-align: center;
  color: var(--text-secondary);
  font-size: 0.875rem;
  background: var(--background);
  border-radius: 0.5rem;
}

.package-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0.625rem 0.75rem;
  background: var(--card-bg);
  border-radius: 0.375rem;
  transition: all 0.2s ease;
}

.package-item:hover {
  background: var(--hover);
}

.package-info {
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
  flex: 1;
  min-width: 0;
}

.package-name-text {
  font-size: 0.875rem;
  font-family: monospace;
  color: var(--text);
  word-break: break-all;
}

.app-name-text {
  font-size: 0.75rem;
  color: var(--text-secondary);
}
</style>
