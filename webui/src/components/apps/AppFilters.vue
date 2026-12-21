<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="apps-filters">
    <div class="page-header-top">
      <MiuixSmallTitle :text="t('apps.title')" class="page-title" />
      <div class="system-toggle" data-page-swipe-ignore @click="toggleSystemApps">
        <span class="system-toggle-label">{{ t('apps.actions.show_system') }}</span>
        <span class="system-toggle-check" @click.stop>
          <MiuixCheckbox :model-value="showSystemApps" @update:model-value="toggleSystemApps" />
        </span>
      </div>
    </div>

    <div class="apps-filters__body">
      <MiuixInput v-model="searchModel" class="search-input" :label="t('apps.search_placeholder')">
        <template #leading>
          <Search :size="16" />
        </template>
        <template #trailing>
          <MiuixIconButton v-if="searchModel" @click="searchModel = ''">
            <X :size="16" />
          </MiuixIconButton>
        </template>
      </MiuixInput>

      <div
        ref="tabsRef"
        :class="['filter-tabs', { 'is-dragging': dragging }]"
        role="tablist"
        data-page-swipe-ignore
        @pointerdown="onTabsPointerDown"
        @pointermove="onTabsPointerMove"
        @pointerup="onTabsPointerUp"
        @pointercancel="onTabsPointerCancel"
        @click.capture="onTabsClickCapture"
      >
        <span class="filter-tabs__thumb" :style="thumbStyle" aria-hidden="true"></span>
        <button
          role="tab"
          :aria-selected="filterType === 'all'"
          :class="['filter-tab', { active: visualIndex === 0 }]"
          @click="setFilter('all')"
        >
          {{ t('apps.tabs.all') }} <span v-if="!loading">({{ totalCount }})</span>
        </button>
        <button
          role="tab"
          :aria-selected="filterType === 'configured'"
          :class="['filter-tab', { active: visualIndex === 1 }]"
          @click="setFilter('configured')"
        >
          {{ t('apps.tabs.configured') }} ({{ configuredCount }})
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { MiuixCheckbox, MiuixIconButton, MiuixInput, MiuixSmallTitle } from 'miuix-vue'
import { Search, X } from '@lucide/vue'
import { useI18n } from '../../utils/i18n'

type FilterType = 'all' | 'configured'

const props = defineProps<{
  searchQuery: string
  filterType: FilterType
  totalCount: number
  configuredCount: number
  showSystemApps: boolean
  loading?: boolean
}>()

const emit = defineEmits<{
  'update:searchQuery': [string]
  'update:filterType': [FilterType]
  'update:showSystemApps': [boolean]
}>()

const { t } = useI18n()

const searchModel = computed({
  get: () => props.searchQuery,
  set: (val: string) => emit('update:searchQuery', val),
})

const setFilter = (type: FilterType) => emit('update:filterType', type)
const toggleSystemApps = () => emit('update:showSystemApps', !props.showSystemApps)

// 全部 / 已配置 分段滑块：点按切换，横向拖拽跟手，松手吸附到目标段
const tabsRef = ref<HTMLElement | null>(null)
const dragging = ref(false)
const dragOffset = ref(0)
let dragPointerId: number | null = null
let dragStartX = 0
let dragStartIndex = 0
let dragLastX = 0
let dragLastTime = 0
let dragVelocity = 0
let dragMoved = false
let suppressClickUntil = 0

const activeIndex = computed(() => (props.filterType === 'configured' ? 1 : 0))

const thumbStyle = computed(() => ({
  transform: `translateX(calc(${activeIndex.value * 100}% + ${dragOffset.value}px))`,
}))

// 拖过中点就把高亮提前交给目标段，手感跟最终落点一致
const visualIndex = computed(() => {
  if (!dragging.value) return activeIndex.value
  const half = dragHalfWidth()
  if (dragOffset.value > half * 0.5) return Math.min(1, dragStartIndex + 1)
  if (dragOffset.value < -half * 0.5) return Math.max(0, dragStartIndex - 1)
  return dragStartIndex
})

function dragHalfWidth() {
  const el = tabsRef.value
  if (!el) return 0
  // 容器左右各 4px padding，滑块宽度 = (宽度 - 8) / 2
  return Math.max(0, (el.clientWidth - 8) / 2)
}

function onTabsPointerDown(event: globalThis.PointerEvent) {
  if (dragPointerId !== null) return
  if (event.pointerType === 'mouse' && event.button !== 0) return
  dragPointerId = event.pointerId
  dragStartX = event.clientX
  dragLastX = event.clientX
  dragLastTime = event.timeStamp
  dragVelocity = 0
  dragStartIndex = activeIndex.value
  dragOffset.value = 0
  dragMoved = false
}

function onTabsPointerMove(event: globalThis.PointerEvent) {
  if (event.pointerId !== dragPointerId) return
  const deltaX = event.clientX - dragStartX
  if (!dragMoved) {
    if (Math.abs(deltaX) < 6) return
    dragMoved = true
    dragging.value = true
    tabsRef.value?.setPointerCapture?.(event.pointerId)
  }

  const half = dragHalfWidth()
  if (half <= 0) return
  const min = -dragStartIndex * half
  const max = (1 - dragStartIndex) * half
  dragOffset.value = Math.max(min, Math.min(max, deltaX))

  const elapsed = event.timeStamp - dragLastTime
  if (elapsed > 0) {
    dragVelocity = (event.clientX - dragLastX) / elapsed
  }
  dragLastX = event.clientX
  dragLastTime = event.timeStamp
  event.preventDefault()
}

function finishTabsDrag(event: globalThis.PointerEvent, cancelled: boolean) {
  if (event.pointerId !== dragPointerId) return

  const half = dragHalfWidth() || 1
  let next = dragStartIndex
  if (dragMoved && !cancelled) {
    if (dragOffset.value > half * 0.25 || dragVelocity > 0.5) {
      next = Math.min(1, dragStartIndex + 1)
    } else if (dragOffset.value < -half * 0.25 || dragVelocity < -0.5) {
      next = Math.max(0, dragStartIndex - 1)
    }
  }

  if (dragMoved) {
    suppressClickUntil = window.performance.now() + 250
  }
  if (dragPointerId !== null && tabsRef.value?.hasPointerCapture?.(dragPointerId)) {
    tabsRef.value.releasePointerCapture(dragPointerId)
  }
  dragPointerId = null
  dragging.value = false
  dragOffset.value = 0
  dragMoved = false

  if (!cancelled && next !== dragStartIndex) {
    setFilter(next === 1 ? 'configured' : 'all')
  }
}

function onTabsPointerUp(event: globalThis.PointerEvent) {
  finishTabsDrag(event, false)
}

function onTabsPointerCancel(event: globalThis.PointerEvent) {
  finishTabsDrag(event, true)
}

function onTabsClickCapture(event: globalThis.MouseEvent) {
  if (window.performance.now() >= suppressClickUntil) return
  event.preventDefault()
  event.stopPropagation()
}
</script>

<style scoped>
.apps-filters {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

/* 标题行：MiuixSmallTitle 自带 8px 28px 内边距，文字与卡片内容左对齐；勾选框贴右 12px */
.page-header-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  padding-right: 12px;
}

.page-title {
  flex: 1 1 auto;
  min-width: 0;
}

.system-toggle {
  display: inline-flex;
  align-items: center;
  gap: 0.5rem;
  flex: 0 0 auto;
  padding: 0.375rem 0.25rem;
  color: var(--text-secondary);
  font-size: 0.875rem;
  line-height: 1.2;
  white-space: nowrap;
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
  user-select: none;
  -webkit-user-select: none;
}

.system-toggle:active {
  opacity: 0.8;
}

.system-toggle-check {
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

/* 未勾选时 miuix 的 secondary 配色在深色背景上太暗，补一圈边框保证可辨认 */
.system-toggle :deep(.m-checkbox[aria-checked='false'] .m-checkbox__bg) {
  box-shadow: inset 0 0 0 1.5px var(--border);
}

/* 搜索框与分段控件与卡片同宽（两侧 12px 内缩） */
.apps-filters__body {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 0 12px;
}

/* MiuixInput 自带圆角底色与聚焦描边（内联 box-shadow），这里只限宽 */
.search-input {
  width: 100%;
  max-width: 400px;
}

.filter-tabs {
  position: relative;
  display: flex;
  padding: 0.25rem;
  /* 宽屏下两个 tab 各自 flex:1 会被拉到近 500px 宽，这里限宽保持分段控件的观感 */
  max-width: 32rem;
  border-radius: var(--radius-md);
  background: var(--surface-muted);
  touch-action: pan-y;
}

.filter-tabs__thumb {
  position: absolute;
  top: 0.25rem;
  bottom: 0.25rem;
  left: 0.25rem;
  width: calc(50% - 0.25rem);
  border-radius: var(--radius-sm);
  background: var(--card-bg);
  box-shadow: var(--shadow-sm);
  transition: transform 0.24s cubic-bezier(0.25, 1, 0.5, 1);
  pointer-events: none;
}

.filter-tabs.is-dragging .filter-tabs__thumb {
  transition: none;
}

.filter-tab {
  position: relative;
  z-index: 1;
  flex: 1;
  padding: 0.5rem 1rem;
  background: transparent;
  border: none;
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: color 0.2s ease;
  white-space: nowrap;
  text-align: center;
  -webkit-tap-highlight-color: transparent;
  user-select: none;
  -webkit-user-select: none;
}

.filter-tab.active {
  color: var(--primary);
  font-weight: 600;
}
</style>
