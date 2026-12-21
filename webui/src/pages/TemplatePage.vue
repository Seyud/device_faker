<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="page template-page">
    <Transition :name="viewTransitionName" @after-enter="handleViewAfterEnter">
      <OnlineTemplateLibraryView
        v-if="onlineTemplatesStore.libraryOpen"
        key="online-library"
        @close="closeOnlineLibrary"
      />

      <div v-else key="template-list" class="template-home-view">
        <TemplateHeader
          :locale="locale"
          @open-online="showOnlineLibrary"
          @open-create="showCreateDialog"
          @open-transfer="showTransferDialog"
          @search="handleSearch"
        />

        <MiuixCard v-if="conflictingPackages.length > 0" class="card conflict-card">
          <div class="conflict-banner">
            <div class="conflict-banner-head">
              <strong>{{ t('templates.conflict.banner_title') }}</strong>
            </div>
            <p class="conflict-banner-desc">{{ t('templates.conflict.banner_desc') }}</p>
            <ul class="conflict-list">
              <li v-for="conflict in conflictingPackages" :key="conflict.packageName">
                <code class="conflict-pkg">{{ conflict.packageName }}</code>
                <span class="conflict-effective">
                  {{ t('templates.conflict.effective', { name: conflict.templates[0] }) }}
                </span>
                <span class="conflict-ignored">
                  {{
                    t('templates.conflict.ignored', {
                      names: conflict.templates.slice(1).join(', '),
                    })
                  }}
                </span>
              </li>
            </ul>
          </div>
        </MiuixCard>

        <TemplateList
          :entries="filteredTemplates"
          :is-searching="searchQuery.length > 0"
          @export="handleExport"
          @edit="handleEdit"
          @delete="deleteTemplateConfirm"
        />

        <TemplateDialog
          v-if="dialogMounted"
          v-model="dialogVisible"
          :is-editing="isEditing"
          :locale="locale"
          :template-name="editingTemplateName"
          :template-data="editingTemplate"
          @saved="handleTemplateSaved"
        />

        <TemplateTransferDialog v-if="transferDialogMounted" v-model="transferDialogVisible" />
      </div>
    </Transition>
  </div>
</template>

<script setup lang="ts">
import { computed, defineAsyncComponent, onActivated, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import { MiuixCard } from 'miuix-vue'
import TemplateHeader from '../components/templates/TemplateHeader.vue'
import TemplateList from '../components/templates/TemplateList.vue'
import OnlineTemplateLibraryView from '../components/OnlineTemplateLibraryView.vue'
import { useConfigStore } from '../stores/config'
import { useOnlineTemplatesStore } from '../stores/onlineTemplates'
import { useModalHistory } from '../composables/useModalHistory'
import { useI18n } from '../utils/i18n'
import { confirmDialog } from '../utils/dialog'
import { copyTextToClipboard, stringifyTemplatesToToml } from '../utils/templateTransfer'
import { findConflictingPackages } from '../utils/config'
import { toast } from 'kernelsu-alt'
import type { Template } from '../types'

const TemplateDialog = defineAsyncComponent(
  () => import('../components/templates/TemplateDialog.vue')
)
const TemplateTransferDialog = defineAsyncComponent(
  () => import('../components/templates/TemplateTransferDialog.vue')
)

const configStore = useConfigStore()
const onlineTemplatesStore = useOnlineTemplatesStore()
const { libraryOpen } = storeToRefs(onlineTemplatesStore)
const { t, locale } = useI18n()

const searchQuery = ref('')
const viewTransitionName = ref<'template-library-forward' | 'template-library-back'>(
  'template-library-forward'
)

const allTemplates = computed(() => configStore.templateEntries)

/**
 * 被多个模板同时声明的包名。运行时只取第一个模板，其余静默忽略
 * —— 这是「配了三星却生效 iQOO」的根因，必须在模板页显式告警。
 */
const conflictingPackages = computed(() => findConflictingPackages(allTemplates.value))

const filteredTemplates = computed(() => {
  if (!searchQuery.value.trim()) {
    return allTemplates.value
  }

  const tokens = searchQuery.value.toLowerCase().trim().split(/\s+/).filter(Boolean)

  return allTemplates.value.filter(({ name, template }) => {
    const searchFields = [
      name,
      template.brand || '',
      template.model || '',
      template.build_id || '',
      template.device || '',
      template.manufacturer || '',
      template.product || '',
      template.board || '',
      template.soc_model || '',
      template.description || '',
    ]

    // 与在线模板库一致：多关键词按「全部命中」匹配，描述里的多段信息也能搜到
    const haystack = searchFields.join(' ').toLowerCase()
    return tokens.every((token) => haystack.includes(token))
  })
})

function handleSearch(query: string) {
  searchQuery.value = query
}

const dialogVisible = ref(false)
const transferDialogVisible = ref(false)
// 首次打开后保持挂载：关闭时立刻 v-if 卸载会把 MiuixDialog 的退场动画（AnimatePresence）一起拆掉
const dialogMounted = ref(false)
const transferDialogMounted = ref(false)
watch(dialogVisible, (visible) => {
  if (visible) dialogMounted.value = true
})
watch(transferDialogVisible, (visible) => {
  if (visible) transferDialogMounted.value = true
})
const isEditing = ref(false)
const editingTemplateName = ref<string | null>(null)
const editingTemplate = ref<Template | null>(null)

function showOnlineLibrary() {
  viewTransitionName.value = 'template-library-forward'
  onlineTemplatesStore.openLibrary()
  void onlineTemplatesStore.ensureCatalogLoaded()
}

function closeOnlineLibrary() {
  viewTransitionName.value = 'template-library-back'
  onlineTemplatesStore.closeLibrary()
}

function handleViewAfterEnter() {
  window.dispatchEvent(new Event('resize'))
}

useModalHistory(libraryOpen, closeOnlineLibrary)
useModalHistory(dialogVisible, () => {
  dialogVisible.value = false
})
useModalHistory(transferDialogVisible, () => {
  transferDialogVisible.value = false
})

function showCreateDialog() {
  isEditing.value = false
  editingTemplateName.value = null
  editingTemplate.value = null
  dialogVisible.value = true
}

function showTransferDialog() {
  transferDialogVisible.value = true
}

function handleEdit(name: string, template: Template) {
  isEditing.value = true
  editingTemplateName.value = name
  editingTemplate.value = template
  dialogVisible.value = true
}

async function handleExport(name: string, template: Template) {
  try {
    const content = stringifyTemplatesToToml({ [name]: template })
    const copied = await copyTextToClipboard(content)
    toast(
      copied
        ? t('templates.messages.export_copy_success')
        : t('templates.messages.export_copy_failed')
    )
  } catch (error) {
    console.error('Export template failed:', error)
    toast(t('templates.messages.export_copy_failed'))
  }
}

async function deleteTemplateConfirm(name: string) {
  try {
    await confirmDialog(
      t('templates.dialog.delete_confirm', { name }),
      t('templates.dialog.delete_title'),
      {
        confirmButtonText: t('common.delete'),
        cancelButtonText: t('common.cancel'),
        className: 'delete-confirm-box',
        overlayClass: 'delete-confirm-modal',
      }
    )

    configStore.deleteTemplate(name)
    await configStore.saveConfig()
    toast(t('templates.messages.deleted'))
  } catch (e) {
    if (e === 'cancel') return
    console.error('Delete template failed:', e)
    const errorMessage = e instanceof Error ? e.message : String(e)
    toast(`${t('common.failed')}: ${errorMessage}`)
  }
}

function handleTemplateSaved() {
  // 保存后无需额外动作，保留扩展点
}

onActivated(() => {
  // KeepAlive 激活时触发一次尺寸计算，确保列表布局正确
  window.dispatchEvent(new Event('resize'))
})
</script>

<style scoped>
/* .page 只给顶部 12px（全局 .page 不带横向内边距），横向缩进全部交给 .card 的 12px 外边距。
   position: relative 是视图切换动画的定位基准：离场视图绝对定位铺满，进场视图 relative 叠在上面。 */
.template-page {
  --template-view-slide-distance: 1.25rem;
  position: relative;
  display: flex;
  flex-direction: column;
  width: 100%;
  max-width: 100%;
  box-sizing: border-box;
  overflow: hidden;
}

/* 子块各自带外边距（卡片 12px、搜索框 12px），这里不加 gap，否则每个沟槽都会翻倍。 */
.template-home-view {
  display: flex;
  flex-direction: column;
  width: 100%;
}

/* 包名重复配置告警：多个模板声明同一包名时只有第一个生效。
   miuix 没有 warning token，底色保留琥珀色，通过 --m-card-color 注入卡片（容器颜色走 CSS 变量）。 */
.conflict-card {
  --m-card-color: rgba(245, 158, 11, 0.1);
}

.conflict-banner {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 0.75rem 0.875rem;
  color: var(--m-color-on-surface-container);
}

.conflict-banner-head strong {
  color: #b45309;
}

.conflict-banner-desc {
  margin: 0;
  font-size: var(--m-text-body2-size);
  line-height: 1.5;
  color: var(--m-color-on-surface-variant-summary);
}

.conflict-list {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.conflict-list li {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
  font-size: var(--m-text-footnote1-size);
}

.conflict-pkg {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: var(--m-text-footnote2-size);
  padding: 0.0625rem 0.3125rem;
  border-radius: var(--m-radius-xs);
  background: var(--m-color-surface-container-high);
}

.conflict-effective {
  color: #b45309;
}

.conflict-ignored {
  color: var(--m-color-on-surface-variant-summary);
  text-decoration: line-through;
}

html.dark .conflict-banner-head strong,
html.dark .conflict-effective {
  color: #fbbf24;
}

.template-library-forward-enter-active,
.template-library-forward-leave-active,
.template-library-back-enter-active,
.template-library-back-leave-active {
  transition:
    opacity 220ms ease,
    transform 260ms cubic-bezier(0.22, 1, 0.36, 1);
  will-change: opacity, transform;
}

/* WebView 83 不认 inset：拆成四条 longhand。 */
.template-library-forward-leave-active,
.template-library-back-leave-active {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 1;
  width: 100%;
}

.template-library-forward-enter-active,
.template-library-back-enter-active {
  position: relative;
  z-index: 2;
}

.template-library-forward-enter-from {
  opacity: 0;
  transform: translate3d(var(--template-view-slide-distance), 0, 0);
}

.template-library-forward-leave-to {
  opacity: 0;
  transform: translate3d(calc(var(--template-view-slide-distance) * -1), 0, 0);
}

.template-library-back-enter-from {
  opacity: 0;
  transform: translate3d(calc(var(--template-view-slide-distance) * -1), 0, 0);
}

.template-library-back-leave-to {
  opacity: 0;
  transform: translate3d(var(--template-view-slide-distance), 0, 0);
}

@media (prefers-reduced-motion: reduce) {
  .template-library-forward-enter-active,
  .template-library-forward-leave-active,
  .template-library-back-enter-active,
  .template-library-back-leave-active {
    transition-duration: 1ms;
  }

  .template-library-forward-enter-from,
  .template-library-forward-leave-to,
  .template-library-back-enter-from,
  .template-library-back-leave-to {
    transform: none;
  }
}
</style>

<style>
.delete-confirm-modal {
  backdrop-filter: blur(12px) saturate(120%) !important;
  background-color: rgba(0, 0, 0, 0.15) !important;
}

.dark .delete-confirm-modal {
  backdrop-filter: blur(12px) saturate(120%) !important;
  background-color: rgba(0, 0, 0, 0.4) !important;
}

.delete-confirm-box {
  background: rgba(255, 255, 255, 0.95) !important;
  backdrop-filter: blur(40px) saturate(150%) brightness(1.1) !important;
  border: 1px solid rgba(0, 0, 0, 0.1) !important;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.1) !important;
}

.dark .delete-confirm-box {
  background: rgba(20, 20, 20, 0.6) !important;
  backdrop-filter: blur(40px) saturate(150%) brightness(0.9) !important;
  border: 1px solid rgba(255, 255, 255, 0.15) !important;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.5) !important;
}
</style>
