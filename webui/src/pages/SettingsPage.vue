<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="page">
    <MiuixSmallTitle :text="t('settings.display.title')" />

    <MiuixCard class="card">
      <!-- 主题 / 语言：MiuixSelectField 本身就是一条完整的 miuix 偏好行（标题 + 摘要 + 当前值 + 箭头） -->
      <MiuixSelectField
        v-model="currentTheme"
        :title="t('settings.display.theme.label')"
        :summary="t('settings.display.theme.desc')"
        :options="themeOptions"
        :aria-label="t('settings.display.theme.label')"
        @change="onThemeChange"
      />
      <MiuixSelectField
        v-model="currentLanguage"
        :title="t('settings.display.language.label')"
        :summary="t('settings.display.language.desc')"
        :options="languageOptions"
        :aria-label="t('settings.display.language.label')"
        @change="onLanguageChange"
      />
      <MiuixBasicComponent
        :title="t('settings.display.floating_nav.label')"
        :summary="t('settings.display.floating_nav.desc')"
      >
        <template #start>
          <PanelBottom :size="20" class="setting-icon" />
        </template>
        <template #end>
          <MiuixSwitch v-model="floatingNav" @change="onFloatingNavChange" />
        </template>
      </MiuixBasicComponent>
    </MiuixCard>

    <MiuixSmallTitle :text="t('settings.tools.title')" />

    <MiuixCard class="card">
      <MiuixBasicComponent
        :title="t('settings.tools.convert.label')"
        :summary="t('settings.tools.convert.desc')"
      >
        <template #start>
          <FileUp :size="20" class="setting-icon" />
        </template>
        <template #end>
          <MiuixButton type="primary" :disabled="converting" @click="startConversion">
            {{ t('settings.tools.convert.btn') }}
          </MiuixButton>
        </template>
      </MiuixBasicComponent>
    </MiuixCard>

    <MiuixSmallTitle :text="t('settings.module.title')" />

    <MiuixCard class="card">
      <MiuixBasicComponent
        :title="t('settings.module.debug.label')"
        :summary="t('settings.module.debug.desc')"
      >
        <template #start>
          <Bug :size="20" class="setting-icon" />
        </template>
        <template #end>
          <MiuixSwitch v-model="debugMode" @change="onDebugChange" />
        </template>
      </MiuixBasicComponent>
    </MiuixCard>

    <!-- 转换结果对话框 -->
    <AppDialog
      v-model="convertDialogVisible"
      :title="t('settings.dialog.result.title')"
      :close-on-click-modal="false"
    >
      <MiuixIconButton class="dialog-close" @click="convertDialogVisible = false">
        <X :size="18" />
      </MiuixIconButton>

      <div class="template-form">
        <MiuixInput
          v-model="convertedTemplateName"
          :label="t('settings.dialog.result.template_name_label')"
        />
        <MiuixInput
          v-model="convertedContent"
          class="form-item-wide code-font"
          :label="t('settings.dialog.result.preview_label')"
          :single-line="false"
          readonly
        />
      </div>

      <div class="dialog-footer">
        <MiuixButton @click="convertDialogVisible = false">{{ t('common.cancel') }}</MiuixButton>
        <MiuixButton type="primary" @click="saveConvertedTemplate">{{
          t('settings.dialog.result.btn_save')
        }}</MiuixButton>
      </div>
    </AppDialog>
  </div>
</template>

<script setup lang="ts">
import { ref, watch, computed, onActivated } from 'vue'
import {
  MiuixBasicComponent,
  MiuixButton,
  MiuixCard,
  MiuixIconButton,
  MiuixInput,
  MiuixSmallTitle,
  MiuixSwitch,
} from 'miuix-vue'
import AppDialog from '../components/shared/AppDialog.vue'
import { Bug, FileUp, PanelBottom, X } from '@lucide/vue'
import MiuixSelectField from '../components/shared/MiuixSelectField.vue'
import { useConfigStore } from '../stores/config'
import { useSettingsStore } from '../stores/settings'
import { useI18n } from '../utils/i18n'
import { toast } from 'kernelsu-alt'
import type { Template } from '../types'
import { parseFirstTemplateFromToml } from '../utils/templateTransfer'
import { readZipEntries } from '../utils/zipReader'
import { convertZipEntriesToTemplate } from '../utils/propsToTemplate'

const configStore = useConfigStore()
const settingsStore = useSettingsStore()
const { t } = useI18n()

const currentTheme = ref(settingsStore.theme)
const currentLanguage = ref(settingsStore.language)
const floatingNav = ref(settingsStore.floatingNav)
const debugMode = ref(configStore.config.debug || false)

const convertDialogVisible = ref(false)
const converting = ref(false)
const convertedTemplate = ref<Template | null>(null)
const convertedTemplateName = ref('')
const convertedContent = ref('')

function onThemeChange(value: string | number) {
  settingsStore.setTheme(value as 'system' | 'light' | 'dark')
}

function onLanguageChange(value: string | number) {
  settingsStore.setLanguage(value as 'system' | 'zh' | 'en' | 'tr')
}

function onFloatingNavChange(value: boolean) {
  settingsStore.setFloatingNav(value)
}

const themeOptions = computed(() => [
  { value: 'system', label: t('settings.display.theme.system') },
  { value: 'light', label: t('settings.display.theme.light') },
  { value: 'dark', label: t('settings.display.theme.dark') },
])

const languageOptions = computed(() => [
  { value: 'system', label: t('settings.display.language.system') },
  { value: 'zh', label: t('settings.display.language.zh') },
  { value: 'en', label: t('settings.display.language.en') },
  { value: 'tr', label: t('settings.display.language.tr') },
])

async function onDebugChange(value: boolean) {
  configStore.config.debug = value
  try {
    await configStore.saveConfig()
    toast(value ? t('settings.messages.debug_enabled') : t('settings.messages.debug_disabled'))
  } catch {
    toast(t('settings.messages.save_failed'))
  }
}

function pickZipFile(): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = '.zip'
    input.onchange = (event) => {
      const target = event.target as HTMLInputElement
      const file = target.files?.[0] || null
      resolve(file)
    }
    input.click()
  })
}

async function startConversion() {
  if (converting.value) return

  if (import.meta.env?.DEV) {
    const { mockConfig } = await import('../utils/mockData')
    const { templateData, defaultName } = parseFirstTemplateFromToml(mockConfig)
    convertedTemplate.value = templateData
    convertedTemplateName.value = defaultName
    convertedContent.value = mockConfig
    convertDialogVisible.value = true
    return
  }

  const file = await pickZipFile()
  if (!file) {
    return
  }

  converting.value = true

  try {
    // ZIP 在 WebView 内直接解析：不落盘、不 fork CLI、不依赖 manager 版本
    const entries = await readZipEntries(await file.arrayBuffer())
    const { name, template, toml } = convertZipEntriesToTemplate(entries)
    convertedTemplate.value = template
    convertedTemplateName.value = name
    convertedContent.value = toml
    convertDialogVisible.value = true
  } catch (err) {
    toast(
      `${t('settings.messages.convert_failed')}: ${err instanceof Error ? err.message : String(err)}`
    )
    console.error(err)
  } finally {
    converting.value = false
  }
}

async function saveConvertedTemplate() {
  if (!convertedTemplateName.value) {
    toast(t('settings.dialog.result.template_name_placeholder'))
    return
  }
  if (!convertedTemplate.value) return

  try {
    configStore.setTemplate(convertedTemplateName.value, convertedTemplate.value)
    await configStore.saveConfig()
    toast(t('settings.messages.template_saved'))
    convertDialogVisible.value = false
  } catch (err) {
    toast(
      `${t('settings.messages.save_failed')}: ${err instanceof Error ? err.message : String(err)}`
    )
  }
}

// 监听配置变化（只创建一次监听器）
watch(
  () => configStore.config.debug,
  (newDebug: boolean | undefined) => {
    const newValue = newDebug || false
    if (debugMode.value !== newValue) {
      debugMode.value = newValue
    }
  }
)

// KeepAlive 激活时同步最新配置
onActivated(() => {
  currentTheme.value = settingsStore.theme
  currentLanguage.value = settingsStore.language
  floatingNav.value = settingsStore.floatingNav
  debugMode.value = configStore.config.debug || false
})
</script>

<style scoped>
/* 图标：lucide 走 currentColor，直接取 miuix 主色 */
.setting-icon {
  color: var(--m-color-primary);
}

/* Code font for preview（miuix 输入框的字体要落到内部 field 上） */
.code-font :deep(.m-input__field) {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}

/* 预览框：原 van-field textarea rows=10 ≈ 12rem */
.form-item-wide :deep(.m-input__field) {
  min-height: 12rem;
}

.template-form {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.form-tip {
  font-size: 0.75rem;
  color: var(--text-secondary);
  margin-top: 0.25rem;
}
</style>
