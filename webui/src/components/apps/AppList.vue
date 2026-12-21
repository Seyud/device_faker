<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="apps-list card-grid">
    <template v-if="loading">
      <MiuixCard v-for="i in 15" :key="i" class="card app-card">
        <div class="app-row app-row--skeleton">
          <div class="app-icon-container">
            <div class="skeleton-loader icon-placeholder"></div>
          </div>
          <div class="app-info">
            <div class="skeleton-loader name-placeholder"></div>
            <div class="skeleton-loader package-placeholder"></div>
          </div>
          <div class="app-row-end">
            <div class="skeleton-loader badge-placeholder"></div>
            <div class="skeleton-loader badge-placeholder short"></div>
          </div>
        </div>
      </MiuixCard>
    </template>

    <template v-else>
      <MiuixCard v-for="app in apps" :key="app.packageName" class="card app-card">
        <MiuixBasicComponent
          class="app-row"
          clickable
          :title="app.appName"
          :summary="app.packageName"
          @click="emit('select', app)"
        >
          <template #start>
            <div class="app-icon-container" :data-package="app.packageName">
              <div
                v-if="
                  !appIcons[app.packageName] ||
                  (appIcons[app.packageName] !== 'fallback' && !iconLoaded[app.packageName])
                "
                class="skeleton-loader icon-placeholder"
              ></div>
              <img
                v-if="appIcons[app.packageName] && appIcons[app.packageName] !== 'fallback'"
                :src="appIcons[app.packageName]"
                class="app-icon-img"
                :class="{ loaded: iconLoaded[app.packageName] }"
                alt=""
                loading="lazy"
                @load="onIconLoad(app.packageName)"
                @error="onIconError(app.packageName)"
              />
              <Smartphone
                v-if="appIcons[app.packageName] === 'fallback'"
                :size="40"
                class="app-icon-fallback"
              />
            </div>
          </template>

          <template #end>
            <span class="app-row-end">
              <span class="app-status-group">
                <span v-if="app.configured && app.inherited" class="badge badge--info">
                  <Link :size="14" />
                  {{ t('apps.status.inherited') }}
                </span>
                <span v-else-if="app.configured" class="badge badge--success">
                  <Check :size="14" />
                  {{ t('apps.status.configured') }}
                </span>
                <span v-else class="badge badge--muted">{{ t('apps.status.unconfigured') }}</span>
                <span v-if="!isInstalled(app)" class="badge badge--danger">
                  {{ t('apps.status.not_installed') }}
                </span>
              </span>
              <ChevronRight :size="20" class="app-chevron" />
            </span>
          </template>
        </MiuixBasicComponent>
      </MiuixCard>

      <div v-if="apps.length === 0" class="empty-state">
        <Smartphone :size="56" class="empty-icon" />
        <p class="empty-text">{{ emptyText }}</p>
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, watch } from 'vue'
import { MiuixBasicComponent, MiuixCard } from 'miuix-vue'
import { Smartphone, ChevronRight, Check, Link } from '@lucide/vue'
import { useI18n } from '../../utils/i18n'
import { useAppIcons } from '../../composables/useAppIcons'
import type { InstalledApp } from '../../types'

type AppListItem = InstalledApp & { configured: boolean; inherited: boolean }

const props = defineProps<{
  apps: AppListItem[]
  emptyText: string
  loading: boolean
}>()

const emit = defineEmits<{ select: [AppListItem] }>()

const { t } = useI18n()
const { appIcons, iconLoaded, onIconLoad, onIconError, setupIconObserver, teardownIconObserver } =
  useAppIcons()

const isInstalled = (app: InstalledApp) => app.installed !== false

const loading = computed(() => props.loading)

watch(
  () => [props.apps, props.loading],
  () => {
    nextTick(() => setupIconObserver())
  }
)

onMounted(() => {
  setupIconObserver()
})

onUnmounted(() => {
  teardownIconObserver()
})
</script>

<style scoped>
.apps-list {
  /*
   * 宽屏自动分列：单卡最窄 22rem，内容列 960px 时是两列、手机竖屏仍是一列。
   * min(100%, 22rem) 保证极窄容器不会因为最小列宽溢出。两侧内缩与沟槽由 .card-grid 给 12px。
   */
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 22rem), 1fr));
  align-items: start;
}

/*
 * 列表卡片不使用毛玻璃：backdrop-filter 是 WebView 滚动中最昂贵的绘制操作，
 * 几百张卡逐帧实时高斯模糊必然掉帧。MiuixCard 走不透明 surface-container 背景。
 * 跳过视口外卡片的布局/绘制（近似虚拟化），auto 关键字记录上次实际高度。
 */
.apps-list .app-card {
  contain: layout style paint;
  content-visibility: auto;
  contain-intrinsic-size: auto 96px;
}

.app-row {
  user-select: none;
  -webkit-user-select: none;
}

/*
 * miuix 的按压指示层（.m-basic-component--clickable::after）用 inset 定位，
 * Chrome 83 不认 inset，整个伪元素没有尺寸。这里补一条等价的四边写法。
 */
.app-row::after {
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
}

/* title/summary 由 MiuixBasicComponent 用 MiuixText 渲染，补回单行省略 */
.app-row :deep(.m-basic-component__center) {
  align-items: stretch;
}

.app-row :deep(.m-basic-component__center .m-text) {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 徽标在右侧，窄屏上允许尾区收缩并换行，否则标题会被压到只剩几个字 */
.app-row :deep(.m-basic-component__end) {
  flex: 0 1 auto;
  min-width: 0;
}

.app-row--skeleton {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 56px;
  padding: 16px;
  pointer-events: none;
}

.app-icon-container {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 48px;
  height: 48px;
  flex-shrink: 0;
  border-radius: var(--m-radius-sm);
  overflow: hidden;
  background: var(--m-color-secondary-container);
}

@keyframes shimmer {
  0% {
    background-position: -200% 0;
  }
  100% {
    background-position: 200% 0;
  }
}

.app-icon-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  border-radius: var(--m-radius-sm);
  opacity: 0;
  transition: opacity 0.3s ease;
}

.app-icon-img.loaded {
  opacity: 1;
}

.app-icon-fallback {
  color: var(--m-color-primary);
}

.app-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.app-row-end {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  min-width: 0;
}

.app-status-group {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.375rem;
  flex-wrap: wrap;
  min-width: 0;
}

.app-chevron {
  flex: none;
  color: var(--m-color-on-surface-variant-actions);
}

.skeleton-loader {
  background: linear-gradient(90deg, var(--border) 25%, var(--card-bg) 50%, var(--border) 75%);
  background-size: 200% 100%;
  animation: shimmer 1.5s infinite linear;
  border-radius: 0.25rem;
  opacity: 0.7;
}

.dark .skeleton-loader {
  background: linear-gradient(
    90deg,
    rgba(255, 255, 255, 0.05) 25%,
    rgba(255, 255, 255, 0.1) 50%,
    rgba(255, 255, 255, 0.05) 75%
  );
}

.icon-placeholder {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  border-radius: var(--m-radius-sm);
  z-index: 1;
}

.name-placeholder {
  height: 1rem;
  width: 60%;
  margin-bottom: 0.5rem;
}

.package-placeholder {
  height: 0.75rem;
  width: 40%;
  margin-bottom: 0.5rem;
}

.badge-placeholder {
  height: 1.25rem;
  width: 5rem;
  display: inline-block;
  border-radius: 0.25rem;
}

.badge-placeholder.short {
  width: 3rem;
}
</style>
