<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <section class="online-library-view">
    <MiuixCard class="card library-hero">
      <div class="library-hero__body">
        <div class="hero-top">
          <MiuixButton class="hero-back" @click="emit('close')">
            <ArrowLeft :size="18" />
            {{ t('templates.online.back') }}
          </MiuixButton>

          <div class="hero-actions">
            <MiuixButton
              class="hero-action"
              type="primary"
              :disabled="onlineTemplatesStore.isRefreshing"
              @click="handleRefresh"
            >
              <RefreshCw :size="16" :class="{ 'spin-icon': onlineTemplatesStore.isRefreshing }" />
              {{ t('templates.online.refresh') }}
            </MiuixButton>
            <MiuixButton
              v-if="onlineTemplatesStore.failedDetailCount > 0"
              class="hero-action"
              :disabled="onlineTemplatesStore.detailsStatus === 'loading'"
              @click="onlineTemplatesStore.retryFailedDetails"
            >
              <RotateCw :size="16" />
              {{ t('templates.online.retry_failed') }}
            </MiuixButton>
          </div>
        </div>

        <div class="hero-copy">
          <MiuixText type="footnote2" class="hero-kicker">
            {{ t('templates.actions.online') }}
          </MiuixText>
          <MiuixText as="h2" type="title3" class="hero-title">
            {{ t('templates.online.title') }}
          </MiuixText>
          <MiuixText type="body2" class="hero-subtitle">
            {{ t('templates.online.subtitle') }}
          </MiuixText>
        </div>
      </div>
    </MiuixCard>

    <MiuixCard class="card control-panel">
      <div class="control-panel__body">
        <MiuixSearchBar
          v-model="searchInput"
          class="library-search"
          :label="t('templates.online.search_placeholder')"
        />

        <div class="chip-group" data-page-swipe-ignore>
          <button
            :class="['filter-chip', { active: onlineTemplatesStore.selectedCategory === 'all' }]"
            type="button"
            @click="onlineTemplatesStore.setSelectedCategory('all')"
          >
            {{ t('templates.categories.all') }}
          </button>
          <button
            v-for="(_, category) in onlineTemplatesStore.templateCategories"
            :key="category"
            :class="['filter-chip', { active: onlineTemplatesStore.selectedCategory === category }]"
            type="button"
            @click="onlineTemplatesStore.setSelectedCategory(category)"
          >
            {{ t(`templates.categories.${category}`) }}
          </button>
        </div>

        <div
          v-if="onlineTemplatesStore.availableBrands.length > 0"
          class="chip-group chip-group--brand"
          data-page-swipe-ignore
        >
          <button
            :class="['brand-chip', { active: onlineTemplatesStore.selectedBrand === null }]"
            type="button"
            @click="onlineTemplatesStore.setSelectedBrand(null)"
          >
            {{ t('templates.categories.all') }}
          </button>
          <button
            v-for="brand in onlineTemplatesStore.availableBrands"
            :key="brand"
            :class="['brand-chip', { active: onlineTemplatesStore.selectedBrand === brand }]"
            type="button"
            @click="onlineTemplatesStore.setSelectedBrand(brand)"
          >
            {{ brand }}
          </button>
        </div>
      </div>
    </MiuixCard>

    <MiuixCard class="card status-strip">
      <div class="status-strip__body">
        <div class="status-badges">
          <span class="source-badge">
            {{ t('templates.online.status.source', { source: currentSourceLabel }) }}
          </span>
          <span
            v-if="onlineTemplatesStore.isFallbackSource"
            class="source-badge source-badge--fallback"
          >
            {{ t('templates.online.status.fallback') }}
          </span>
          <span
            v-if="onlineTemplatesStore.showingCachedData"
            class="source-badge source-badge--cache"
          >
            {{ t('templates.online.status.cached') }}
          </span>
        </div>

        <div class="progress-shell">
          <div class="progress-copy">
            <MiuixText as="strong" type="footnote1" weight="semibold" class="progress-label">
              {{ t('templates.online.progress_label') }}
            </MiuixText>
            <MiuixText type="footnote1" class="progress-text">{{ progressCopy }}</MiuixText>
          </div>
          <div class="progress-track">
            <div class="progress-value" :style="{ width: `${progressPercent}%` }"></div>
          </div>
        </div>
      </div>
    </MiuixCard>

    <MiuixCard v-if="onlineTemplatesStore.loadError" class="card warning-banner">
      <div class="warning-banner__body">
        <TriangleAlert :size="18" />
        <MiuixText type="body2" class="warning-copy">
          {{ onlineTemplatesStore.loadError }}
        </MiuixText>
        <MiuixButton class="hero-action" @click="onlineTemplatesStore.clearLoadError">
          {{ t('common.confirm') }}
        </MiuixButton>
      </div>
    </MiuixCard>

    <div
      v-if="onlineTemplatesStore.indexStatus === 'loading' && !onlineTemplatesStore.hasAnyData"
      class="full-state"
    >
      <MiuixCard class="card state-card">
        <div class="state-card__body">
          <LoaderCircle :size="26" class="spin-icon" />
          <MiuixText type="body1">{{ t('templates.online.loading') }}</MiuixText>
          <div class="state-grid">
            <span v-for="index in 6" :key="index" class="state-skeleton"></span>
          </div>
        </div>
      </MiuixCard>
    </div>

    <div
      v-else-if="onlineTemplatesStore.indexStatus === 'error' && !onlineTemplatesStore.hasAnyData"
      class="full-state"
    >
      <MiuixCard class="card state-card state-card--error">
        <div class="state-card__body">
          <CircleAlert :size="28" />
          <MiuixText type="body1">{{ t('templates.online.errors.no_templates') }}</MiuixText>
          <MiuixButton class="hero-action" type="primary" @click="handleRefresh">
            <RefreshCw :size="16" />
            {{ t('templates.online.refresh') }}
          </MiuixButton>
        </div>
      </MiuixCard>
    </div>

    <div v-else-if="onlineTemplatesStore.filteredRecords.length === 0" class="full-state">
      <MiuixCard class="card state-card">
        <div class="state-card__body">
          <Database :size="26" />
          <MiuixText type="body1">{{ emptyCopy }}</MiuixText>
          <MiuixButton v-if="hasActiveFilters" class="hero-action" @click="clearFilters">
            <X :size="16" />
            {{ t('templates.online.clear_filters') }}
          </MiuixButton>
        </div>
      </MiuixCard>
    </div>

    <div v-else class="result-shell">
      <OnlineTemplateVirtualList
        ref="virtualListRef"
        :items="onlineTemplatesStore.filteredRecords"
        :importing-ids="onlineTemplatesStore.importingIds"
        @retry="onlineTemplatesStore.retryTemplateDetail"
        @import="onlineTemplatesStore.importTemplate"
      />
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { MiuixButton, MiuixCard, MiuixSearchBar, MiuixText } from 'miuix-vue'
import {
  ArrowLeft,
  CircleAlert,
  Database,
  LoaderCircle,
  RefreshCw,
  RotateCw,
  TriangleAlert,
  X,
} from '@lucide/vue'
import OnlineTemplateVirtualList from './OnlineTemplateVirtualList.vue'
import { useOnlineTemplatesStore } from '../stores/onlineTemplates'
import { useI18n } from '../utils/i18n'

type VirtualListExpose = {
  scrollToTop: () => void
}

const emit = defineEmits<{
  close: []
}>()

const onlineTemplatesStore = useOnlineTemplatesStore()
const { t } = useI18n()
const searchInput = ref(onlineTemplatesStore.keyword)
const virtualListRef = ref<VirtualListExpose | null>(null)

const currentSourceLabel = computed(() => {
  const source = onlineTemplatesStore.activeSource || onlineTemplatesStore.preferredSource
  return t(`templates.online.sources.${source}`)
})

const hasActiveFilters = computed(() => {
  return Boolean(
    searchInput.value.trim() ||
    onlineTemplatesStore.selectedBrand ||
    onlineTemplatesStore.selectedCategory !== 'all'
  )
})

const progressPercent = computed(() => {
  if (onlineTemplatesStore.progress.total === 0) {
    return 0
  }

  return Math.round(
    (onlineTemplatesStore.progress.resolved / onlineTemplatesStore.progress.total) * 100
  )
})

const progressCopy = computed(() => {
  if (onlineTemplatesStore.progress.total === 0) {
    return t('templates.online.progress_pending')
  }

  if (onlineTemplatesStore.allDetailsResolved) {
    return t('templates.online.progress_complete', {
      count: onlineTemplatesStore.progress.succeeded,
      total: onlineTemplatesStore.progress.total,
      failed: onlineTemplatesStore.progress.failed,
    })
  }

  return t('templates.online.progress_partial', {
    resolved: onlineTemplatesStore.progress.resolved,
    total: onlineTemplatesStore.progress.total,
    pending: onlineTemplatesStore.pendingDetailCount,
  })
})

const emptyCopy = computed(() => {
  if (hasActiveFilters.value) {
    return t('templates.online.empty_filtered')
  }

  return t('templates.online.empty_library')
})

function handleRefresh() {
  void onlineTemplatesStore.reloadCatalog()
}

function clearFilters() {
  searchInput.value = ''
  onlineTemplatesStore.setKeyword('')
  onlineTemplatesStore.setSelectedBrand(null)
  onlineTemplatesStore.setSelectedCategory('all')
}

watch(searchInput, (value) => {
  onlineTemplatesStore.setKeyword(value)
})

watch(
  () => [
    onlineTemplatesStore.keyword,
    onlineTemplatesStore.selectedCategory,
    onlineTemplatesStore.selectedBrand,
  ],
  () => {
    virtualListRef.value?.scrollToTop()
  }
)

onMounted(() => {
  void onlineTemplatesStore.ensureCatalogLoaded()
})
</script>

<style scoped>
/*
 * miuix 节奏：卡片自带 12px 内缩与 12px 间距（全局 .card），容器不再加 flex gap，
 * 否则每个沟槽会翻倍到 24px。
 */
.online-library-view {
  display: flex;
  flex-direction: column;
  min-height: calc(100vh - 12rem);
}

/* miuix 按钮是单层 <button class="m-button">，没有 gap，图标和文字要自己隔开。
   display 与 gap 必须写在同一条规则里，构建期才会生成 html.no-flex-gap 的 margin 回退。 */
.hero-back,
.hero-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.45rem;
}

/* miuix 按钮的按压指示层（.m-button::after）用 inset 定位，Chrome 83 不认 inset，
   伪元素没有尺寸。这里补一条等价的四边写法。 */
.hero-back::after,
.hero-action::after {
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
}

.library-hero__body {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding: 1rem;
}

.hero-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  flex-wrap: wrap;
}

.hero-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.5rem;
  flex-wrap: wrap;
  margin-left: auto;
}

.hero-copy {
  min-width: 0;
}

.hero-kicker {
  display: block;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: var(--m-color-primary);
}

.hero-title {
  display: block;
  margin-top: 0.25rem;
}

.hero-subtitle {
  display: block;
  margin-top: 0.35rem;
  color: var(--m-color-on-surface-variant-summary);
}

.control-panel__body {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding: 1rem;
}

/* 卡片自带内边距，SearchBar 自己的 12px 行内缩在这里归零，两条边才对齐 */
.library-search :deep(.m-search-bar__row) {
  padding-left: 0;
  padding-right: 0;
}

.chip-group {
  display: flex;
  gap: 0.5rem;
  overflow-x: auto;
  padding-bottom: 0.15rem;
}

.filter-chip,
.brand-chip {
  flex-shrink: 0;
  padding: 0.5rem 0.875rem;
  border: 0;
  border-radius: var(--m-radius-full);
  background: var(--m-color-secondary-container);
  color: var(--m-color-on-secondary-container);
  font-family: inherit;
  font-size: var(--m-text-footnote1-size);
  font-weight: 500;
  white-space: nowrap;
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
}

.filter-chip.active,
.brand-chip.active {
  background: var(--m-color-primary);
  color: var(--m-color-on-primary);
}

.status-strip__body {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 1rem;
  padding: 1rem;
  align-items: center;
}

.status-badges {
  display: flex;
  gap: 0.5rem;
  flex-wrap: wrap;
}

.source-badge {
  display: inline-flex;
  align-items: center;
  padding: 0.35rem 0.7rem;
  border-radius: var(--m-radius-full);
  background: var(--m-color-tertiary-container);
  color: var(--m-color-on-tertiary-container);
  font-size: var(--m-text-footnote2-size);
  font-weight: 600;
}

.source-badge--fallback {
  background: rgba(245, 158, 11, 0.14);
  color: #b45309;
}

.source-badge--cache {
  background: var(--m-color-secondary-container);
  color: var(--m-color-on-secondary-container);
}

.dark .source-badge--fallback {
  color: #fcd34d;
}

.progress-shell {
  min-width: 0;
}

.progress-copy {
  display: flex;
  justify-content: space-between;
  gap: 0.75rem;
  margin-bottom: 0.55rem;
}

.progress-label {
  flex: none;
}

.progress-text {
  color: var(--m-color-on-surface-variant-summary);
  text-align: right;
}

.progress-track {
  height: 6px;
  border-radius: var(--m-radius-full);
  background: var(--m-color-secondary-container);
  overflow: hidden;
}

.progress-value {
  height: 100%;
  border-radius: inherit;
  background: var(--m-color-primary);
  transition: width 0.25s ease;
}

/* 告警横幅：整张卡换成 error 容器色（miuix 的 --m-card-* 定制点） */
.warning-banner {
  --m-card-color: var(--m-color-error-container);
  --m-card-content-color: var(--m-color-on-error-container);
}

.warning-banner__body {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.875rem 1rem;
}

.warning-copy {
  flex: 1;
  min-width: 0;
}

.full-state,
.result-shell {
  min-height: 26rem;
}

.result-shell {
  height: clamp(28rem, calc(100vh - 24rem), 48rem);
}

.state-card__body {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.9rem;
  min-height: 26rem;
  padding: 2rem;
  text-align: center;
  color: var(--m-color-on-surface-variant-summary);
}

.state-card--error .state-card__body {
  color: var(--m-color-error);
}

.state-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.75rem;
  width: min(100%, 24rem);
}

.state-skeleton {
  display: block;
  height: 1rem;
  border-radius: var(--m-radius-full);
  background: linear-gradient(
    90deg,
    rgba(148, 163, 184, 0.14),
    rgba(148, 163, 184, 0.26),
    rgba(148, 163, 184, 0.14)
  );
  background-size: 220% 100%;
  animation: pulse-slide 1.4s linear infinite;
}

.spin-icon {
  animation: rotate 0.9s linear infinite;
}

@keyframes rotate {
  from {
    transform: rotate(0deg);
  }

  to {
    transform: rotate(360deg);
  }
}

@keyframes pulse-slide {
  from {
    background-position: 200% 0;
  }

  to {
    background-position: -20% 0;
  }
}

@media (max-width: 760px) {
  .hero-top {
    align-items: stretch;
  }

  .hero-actions {
    width: 100%;
    justify-content: stretch;
  }

  .hero-actions .hero-action {
    flex: 1 1 0;
    min-width: 0;
  }

  .status-strip__body {
    grid-template-columns: 1fr;
  }
}
</style>
