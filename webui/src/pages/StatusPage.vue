<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="page status-page">
    <!-- Hero 状态卡：照参考实现的 StatusCard（tilt 按压反馈 + 状态色 + 右下角出血大图标） -->
    <MiuixCard
      class="status-banner"
      press-feedback="tilt"
      :style="{ '--m-card-color': heroCardColor }"
    >
      <MiuixBasicComponent :title="heroTitle" :summary="heroSummary" />
      <!-- 版本信息放在行外（不用 BasicComponent 的 #bottom）：#bottom 会 @pointerdown.stop，
           整块区域按下去卡片收不到 pointerdown，就没有 tilt 按压反馈 -->
      <div class="status-banner__meta">
        <span class="status-transition-slot">
          <Transition name="status-swap">
            <span
              v-if="moduleMetaReady"
              key="module-version"
              class="status-value status-value--resolved"
            >
              {{ moduleVersionDisplay }}
            </span>
            <span
              v-else
              key="module-version-skeleton"
              class="status-value-skeleton status-value-skeleton--wide"
            ></span>
          </Transition>
        </span>
        <span class="status-transition-slot status-transition-slot--build">
          <Transition name="status-swap">
            <span v-if="moduleVersionBuild" key="module-build" class="status-build">{{
              moduleVersionBuild
            }}</span>
            <span
              v-else-if="!moduleMetaReady"
              key="module-build-skeleton"
              class="status-build-skeleton"
            ></span>
            <span v-else key="module-build-empty" class="status-build-placeholder"></span>
          </Transition>
        </span>
      </div>
      <div class="status-banner__icon" :style="{ color: heroIconColor }" aria-hidden="true">
        <VenetianMask :size="136" :stroke-width="1.25" />
      </div>
    </MiuixCard>

    <!-- 两个并排统计块（.card-row + .grow，点一下跳到对应页）
         注意：带 press-feedback 的 MiuixCard 会在 pointerdown 时捕获指针，click 会被重定向到
         卡片自身，行内 BasicComponent 的 click 收不到 —— 所以指针点击挂在卡片上，
         行上的 @click 留给键盘 Enter/Space（重复触发时会因同页而短路） -->
    <div class="card-row">
      <MiuixCard show-indication press-feedback="sink" class="grow" @click="goTo('apps')">
        <MiuixBasicComponent
          clickable
          :title="t('status.items.impersonated_apps_count')"
          @click="goTo('apps')"
        >
          <template #start>
            <Smartphone :size="24" class="status-icon" />
          </template>
        </MiuixBasicComponent>
        <div class="status-stat">
          <span class="status-transition-slot status-transition-slot--stat">
            <Transition name="status-swap">
              <span v-if="configReady" key="device-faker-count" class="status-stat-value">
                {{ deviceFakerCountDisplay }}
              </span>
              <span
                v-else
                key="device-faker-count-skeleton"
                class="status-value-skeleton status-value-skeleton--short"
              ></span>
            </Transition>
          </span>
        </div>
      </MiuixCard>

      <MiuixCard show-indication press-feedback="sink" class="grow" @click="goTo('templates')">
        <MiuixBasicComponent
          clickable
          :title="t('status.items.templates_count')"
          @click="goTo('templates')"
        >
          <template #start>
            <LayoutTemplate :size="24" class="status-icon" />
          </template>
        </MiuixBasicComponent>
        <div class="status-stat">
          <span class="status-transition-slot status-transition-slot--stat">
            <Transition name="status-swap">
              <span v-if="configReady" key="template-count" class="status-stat-value">
                {{ templateCountDisplay }}
              </span>
              <span
                v-else
                key="template-count-skeleton"
                class="status-value-skeleton status-value-skeleton--short"
              ></span>
            </Transition>
          </span>
        </div>
      </MiuixCard>
    </div>

    <MiuixSmallTitle :text="t('status.items.module_status')" />
    <MiuixCard class="card">
      <MiuixBasicComponent
        :title="t('status.follow.title')"
        :summary="t('status.follow.channels')"
        clickable
        @click="followDialogVisible = true"
      >
        <template #start>
          <HeartHandshake :size="24" class="status-icon" />
        </template>
        <template #end>
          <MiuixText>{{ t('status.follow.action') }}</MiuixText>
        </template>
      </MiuixBasicComponent>

      <MiuixBasicComponent
        :title="t('status.translators.title')"
        clickable
        @click="translatorsDialogVisible = true"
      >
        <template #start>
          <Languages :size="24" class="status-icon" />
        </template>
        <template #end>
          <MiuixText>{{ t('status.translators.action') }}</MiuixText>
        </template>
      </MiuixBasicComponent>
    </MiuixCard>

    <!-- 弹窗按需异步加载：不进入首屏关键路径 -->
    <FollowDialog v-if="followDialogMounted" v-model="followDialogVisible" />
    <TranslatorsDialog v-if="translatorsDialogMounted" v-model="translatorsDialogVisible" />
  </div>
</template>

<script setup lang="ts">
import { computed, defineAsyncComponent, onActivated, ref, watch } from 'vue'
import { MiuixBasicComponent, MiuixCard, MiuixSmallTitle, MiuixText } from 'miuix-vue'
import { HeartHandshake, Languages, LayoutTemplate, Smartphone, VenetianMask } from '@lucide/vue'
import { useConfigStore } from '../stores/config'
import { useI18n } from '../utils/i18n'
import { usePageNavigate } from '../composables/usePageNavigate'

const FollowDialog = defineAsyncComponent(() => import('../components/status/FollowDialog.vue'))
const TranslatorsDialog = defineAsyncComponent(
  () => import('../components/status/TranslatorsDialog.vue')
)

const configStore = useConfigStore()
const { t } = useI18n()
const goTo = usePageNavigate()
const followDialogVisible = ref(false)
const translatorsDialogVisible = ref(false)
// 首次打开后保持挂载：关闭时立刻 v-if 卸载会把 MiuixDialog 的退场动画（AnimatePresence）一起拆掉
const followDialogMounted = ref(false)
const translatorsDialogMounted = ref(false)
watch(followDialogVisible, (visible) => {
  if (visible) followDialogMounted.value = true
})
watch(translatorsDialogVisible, (visible) => {
  if (visible) translatorsDialogMounted.value = true
})

// 直接使用 store 中的 computed 属性，避免重复计算
const moduleVersion = computed(() => configStore.moduleVersion)
const configReady = computed(() => configStore.configReady)
const moduleMetaReady = computed(() => configStore.moduleMetaReady)
const moduleVersionDisplay = computed(() =>
  moduleMetaReady.value && moduleVersionMain.value ? moduleVersionMain.value : '--'
)
const moduleVersionMain = computed(() => {
  const v = moduleVersion.value
  const idx = v.indexOf('(')
  return idx > 0 ? v.substring(0, idx).trim() : v
})
const moduleVersionBuild = computed(() => {
  if (!moduleMetaReady.value) {
    return ''
  }

  const v = moduleVersion.value
  const match = v.match(/\((.+)\)/)
  return match ? match[1] : ''
})
const deviceFakerCountDisplay = computed(() =>
  configReady.value ? String(configStore.deviceFakerCount) : '--'
)
const templateCountDisplay = computed(() =>
  configReady.value ? String(configStore.templateCount) : '--'
)

const heroTitle = computed(() =>
  moduleMetaReady.value ? t('status.hero.title_ready') : t('status.hero.title_loading')
)
const heroSummary = computed(() =>
  moduleMetaReady.value ? t('status.hero.summary_ready') : t('status.hero.summary_loading')
)
const heroCardColor = computed(() =>
  moduleMetaReady.value ? 'var(--primary-color-light)' : 'var(--m-color-secondary-container)'
)
const heroIconColor = computed(() =>
  moduleMetaReady.value ? 'var(--primary)' : 'var(--m-color-on-surface-variant-summary)'
)

// KeepAlive 激活时的钩子
onActivated(() => {
  // 页面激活
})
</script>

<style scoped>
/* Hero 卡：参考实现的 StatusCard —— 图标从右下角出血，需要卡片自身 overflow:visible */
.status-banner {
  position: relative;
  overflow: visible;
  margin: 0 12px 12px;
}

/* MiuixCard 内部 .m-card 默认 overflow:hidden，会把出血图标裁掉 */
.status-banner :deep(.m-card) {
  overflow: visible;
}

.status-banner__icon {
  position: absolute;
  right: 8px;
  bottom: -12px;
  line-height: 0;
  opacity: 0.9;
}

.status-banner__meta {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  margin-top: -6px;
  padding: 0 16px 14px;
}

/* 图标：lucide 走 currentColor，直接取 miuix 主色 */
.status-icon {
  color: var(--m-color-primary);
}

.status-value {
  font-size: var(--m-text-body1-size);
  font-weight: 500;
  color: var(--m-color-on-surface-variant-actions);
  font-variant-numeric: tabular-nums;
}

.status-value--resolved {
  display: inline-flex;
  align-items: center;
}

.status-build {
  font-size: var(--m-text-footnote2-size);
  color: var(--m-color-on-surface-variant-summary);
  font-family: monospace;
}

.status-build-placeholder {
  display: inline-flex;
  height: 0.75rem;
}

/*
 * 骨架屏 ↔ 真值的交叉淡入淡出不产生布局跳动：槽位是 inline-grid，
 * 进出场的两个分支被压进同一个网格单元（grid-area: 1/1），
 * 槽位自己保留 min-height，切换时行高不变。
 */
.status-transition-slot {
  display: inline-grid;
  align-items: center;
  justify-items: start;
  min-height: 1.75rem;
}

.status-transition-slot > * {
  grid-area: 1 / 1;
}

.status-transition-slot--build {
  min-height: 0.75rem;
  margin-top: 0.25rem;
}

/* 统计块里的大数字放在行外、卡片内部（不用 BasicComponent 的 #bottom，它自带 @pointerdown.stop，
   按在数字上卡片收不到按压）。标题行只留图标 + 标题，窄屏不挤；数字水平居中 */
.status-stat {
  display: flex;
  justify-content: center;
  margin-top: -6px;
  padding: 0 16px 14px;
}

.status-transition-slot--stat {
  min-height: 1.875rem;
  justify-items: center;
}

.status-stat-value {
  font-size: var(--m-text-title2-size);
  font-weight: 600;
  line-height: 1.2;
  color: var(--m-color-on-surface);
  font-variant-numeric: tabular-nums;
}

.status-value-skeleton,
.status-build-skeleton {
  display: inline-flex;
  border-radius: 999px;
  background: linear-gradient(
    90deg,
    var(--m-color-outline) 25%,
    var(--m-color-surface-container-high) 50%,
    var(--m-color-outline) 75%
  );
  background-size: 200% 100%;
  animation: status-skeleton-shimmer 1.3s linear infinite;
  opacity: 0.8;
}

.status-value-skeleton {
  height: 1.35rem;
  margin-top: 0.15rem;
}

.status-value-skeleton--short {
  width: 2.75rem;
}

.status-value-skeleton--wide {
  width: 7.5rem;
}

.status-build-skeleton {
  width: 4.25rem;
  height: 0.75rem;
  margin-top: 0.25rem;
}

@keyframes status-skeleton-shimmer {
  from {
    background-position: -200% 0;
  }

  to {
    background-position: 200% 0;
  }
}

.status-swap-enter-active,
.status-swap-leave-active {
  transition:
    opacity 0.22s ease,
    transform 0.22s ease;
}

.status-swap-enter-from,
.status-swap-leave-to {
  opacity: 0;
  transform: translateY(6px);
}
</style>
