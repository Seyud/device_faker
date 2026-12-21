<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="template-header">
    <MiuixSmallTitle :text="t('templates.title')" />

    <MiuixInput
      v-model="searchQuery"
      class="template-search"
      :label="t('templates.search.placeholder')"
    >
      <template #leading>
        <Search :size="18" />
      </template>
      <template #trailing>
        <MiuixIconButton v-if="searchQuery" class="template-search-clear" @click="clearSearch">
          <X :size="16" />
        </MiuixIconButton>
      </template>
    </MiuixInput>

    <div class="header-actions" :class="{ 'vertical-layout': locale === 'en' }">
      <MiuixButton class="header-action" @click="emit('open-online')">
        <Download :size="18" />
        {{ t('templates.actions.online') }}
      </MiuixButton>
      <MiuixButton class="header-action" type="primary" @click="emit('open-create')">
        <Plus :size="18" />
        {{ t('templates.actions.new') }}
      </MiuixButton>
      <MiuixButton class="header-action" @click="emit('open-transfer')">
        <ArrowLeftRight :size="18" />
        {{ t('templates.actions.transfer') }}
      </MiuixButton>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ArrowLeftRight, Plus, Download, Search, X } from '@lucide/vue'
import { MiuixButton, MiuixIconButton, MiuixInput, MiuixSmallTitle } from 'miuix-vue'
import { toRefs, ref, watch } from 'vue'
import { useI18n } from '../../utils/i18n'

const props = defineProps<{ locale: string }>()
const { locale } = toRefs(props)
const emit = defineEmits<{
  'open-online': []
  'open-create': []
  'open-transfer': []
  search: [string]
}>()

const { t } = useI18n()
const searchQuery = ref('')

function clearSearch() {
  searchQuery.value = ''
  emit('search', '')
}

watch(searchQuery, (value) => {
  emit('search', value)
})
</script>

<style scoped>
/* 标题 / 搜索 / 按钮各自带 miuix 的行内缩进（SmallTitle 自带 28px，按钮与卡片同 12px），
   容器不再加 gap，否则每个沟槽都会翻倍。 */
.template-header {
  display: flex;
  flex-direction: column;
  width: 100%;
}

/* MiuixInput 的根是 width:100%，带左右外边距会直接撑出容器，这里把宽度扣掉外边距。 */
.template-search {
  margin: 0 12px 12px;
  width: calc(100% - 24px);
}

.template-search-clear {
  --m-icon-button-min-width: 32px;
  --m-icon-button-min-height: 32px;
}

.header-actions {
  display: flex;
  flex-wrap: wrap;
  margin: 0 12px 12px;
}

/* miuix 按钮默认 17px 字号 + 13px/16px 内边距，三颗并排时在手机列宽下放不下，
   这里只把排版收窄（字号/内边距），颜色、按下反馈仍走 miuix 按钮自身。 */
.header-action {
  flex: 1 1 0;
  min-width: 0;
  padding: 10px 8px;
  font-size: var(--m-text-footnote1-size);
  line-height: 1.25;
  text-align: center;
}

/* 不依赖 flex gap（WebView 83 丢弃整条声明）：间距用兄弟选择器的外边距。 */
.header-action + .header-action {
  margin-left: 8px;
}

/* 按钮里是「图标 + 文本节点」，flex gap 的回退规则 `> * + *` 匹配不到文本节点，
   图标右外边距自己补。 */
.header-action :deep(svg) {
  flex-shrink: 0;
  margin-right: 0.375rem;
}

/* 英文文案长：两列网格，最后一颗（导入/导出）通栏。 */
.header-actions.vertical-layout {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.375rem;
}

.header-actions.vertical-layout .header-action {
  width: 100%;
  margin-left: 0;
}

.header-actions.vertical-layout .header-action:last-child {
  grid-column: 1 / -1;
}
</style>
