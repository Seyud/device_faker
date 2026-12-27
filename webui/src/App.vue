<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div :class="['app-container', { dark: isDark }]">
    <MiuixTopAppBar :large="false" title="Device Faker" class="app-top-bar">
      <template #actions>
        <!-- 主页的 hero 卡里已经有版本号，顶栏不重复显示；其它页照旧放右上角（多行显示，避免压到居中标题） -->
        <div v-if="nav.activePage.value !== 'home'" class="app-version">
          <MiuixText type="footnote2" class="app-version-main">
            {{ nav.versionMainDisplay.value }}
          </MiuixText>
          <MiuixText
            v-if="nav.versionBuildDisplay.value"
            type="footnote2"
            class="app-version-build"
          >
            {{ nav.versionBuildDisplay.value }}
          </MiuixText>
        </div>
      </template>
    </MiuixTopAppBar>

    <main class="main-content">
      <div
        ref="pageStageRef"
        :class="['page-stage', { 'page-stage--dragging': swipe.isSwipeDragging.value }]"
        @click.capture="swipe.handleClickCapture"
        @pointercancel="swipe.handlePointerCancel"
        @pointerdown="swipe.handlePointerDown"
        @pointermove="swipe.handlePointerMove"
        @pointerup="swipe.handlePointerEnd"
      >
        <div class="page-track">
          <section
            v-for="page in nav.pages.value"
            :key="page.id"
            :aria-hidden="nav.activePage.value !== page.id"
            class="page-panel"
          >
            <div
              class="page-scroll"
              @touchstart="overscroll.handleTouchStart"
              @touchmove="overscroll.handleTouchMove"
              @touchend="overscroll.handleTouchEnd"
              @touchcancel="overscroll.handleTouchEnd"
            >
              <div class="page-scroll-content">
                <component
                  :is="page.component"
                  v-if="nav.shouldRenderPage(page.id)"
                  class="page-view"
                />
                <PagePlaceholder v-else />
              </div>
            </div>
          </section>
        </div>
      </div>
    </main>

    <div :class="['app-bottom', { 'app-bottom--docked': !settingsStore.floatingNav }]">
      <nav
        v-if="settingsStore.floatingNav"
        ref="floatingNavRef"
        :class="['floating-nav', { 'floating-nav--dragging': navSlider.isDragging.value }]"
        @pointerdown="navSlider.handlePointerDown"
        @pointermove="navSlider.handlePointerMove"
        @pointerup="navSlider.handlePointerEnd"
        @pointercancel="navSlider.handlePointerCancel"
      >
        <span class="nav-thumb" :style="navSlider.thumbStyle.value" aria-hidden="true"></span>
        <button
          v-for="page in nav.pages.value"
          :key="page.id"
          type="button"
          :class="['nav-item', { active: nav.activePage.value === page.id }]"
          :aria-current="nav.activePage.value === page.id ? 'page' : undefined"
          @click="handleFloatingNavClick(page.id)"
        >
          <component :is="page.icon" :size="22" />
          <span class="nav-label">{{ page.label }}</span>
        </button>
      </nav>
      <MiuixNavigationBar
        v-else
        :model-value="nav.activePageIndex.value"
        :items="navItems"
        :show-divider="false"
        @update:model-value="handleNavSelect"
      >
        <template #icon="{ index }">
          <component :is="nav.pages.value[index]?.icon" :size="24" />
        </template>
      </MiuixNavigationBar>
    </div>

    <ConfirmDialogHost />
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, provide, ref, watch } from 'vue'
import { MiuixNavigationBar, MiuixText, MiuixTopAppBar } from 'miuix-vue'
import { useSettingsStore } from './stores/settings'
import { applyThemeToDocument } from './utils/theme'
import { usePageNavigation, PAGE_INDEX_BY_ID } from './composables/usePageNavigation'
import { usePageSwipe } from './composables/usePageSwipe'
import { useNavSlider } from './composables/useNavSlider'
import { useOverscrollBounce } from './composables/useOverscrollBounce'
import { usePageHistory } from './composables/usePageHistory'
import { PAGE_NAVIGATE_KEY } from './composables/usePageNavigate'
import ConfirmDialogHost from './components/shared/ConfirmDialogHost.vue'
import PagePlaceholder from './components/shared/PagePlaceholder.vue'
import type { PageId } from './stores/navigation'

type ResizeObserverInstance = InstanceType<typeof window.ResizeObserver>

let pageStageResizeObserver: ResizeObserverInstance | null = null
let mediaQuery: ReturnType<typeof window.matchMedia> | null = null
let mediaQueryListener: ((event: { matches: boolean }) => void) | null = null

const pageStageRef = ref<HTMLElement | null>(null)
const floatingNavRef = ref<HTMLElement | null>(null)
const settingsStore = useSettingsStore()
const systemPrefersDark = ref(window.matchMedia('(prefers-color-scheme: dark)').matches)

const isDark = computed(() => {
  if (settingsStore.theme === 'system') return systemPrefersDark.value
  return settingsStore.theme === 'dark'
})

// Composables — break circular dependency
const history = usePageHistory()
const nav = usePageNavigation({
  isHandlingPopstate: history.isHandlingPopstate,
  animateToPage: (pageId) => swipe.settleTo(PAGE_INDEX_BY_ID[pageId]),
})
history.bindSetActivePage(nav.setActivePage)

// 页面内的可点卡片（如主页统计块）与底栏/滑页共用同一套切换逻辑
provide(PAGE_NAVIGATE_KEY, (pageId: PageId) => nav.handlePageChange(pageId))

const swipe = usePageSwipe({
  activePage: nav.activePage,
  pageStageWidth: nav.pageStageWidth,
  pageStageRef,
  primeNeighborPages: nav.primeNeighborPages,
  setActivePageSilent: nav.setActivePageSilent,
})

const overscroll = useOverscrollBounce()

const navSlider = useNavSlider({
  navRef: floatingNavRef,
  activeIndex: nav.activePageIndex,
  itemCount: computed(() => nav.pages.value.length),
  // 滑块往右滑 = 选中靠后的页 = 页面内容向左移动，所以进度取负
  onPreview: (index, progress) => swipe.previewTo(index, -progress * nav.pageStageWidth.value),
  onHoverIndex: (index) => {
    const pageId = nav.pages.value[index]?.id
    if (pageId) nav.primeNeighborPages(index)
  },
  onCommit: (index) => {
    const pageId = nav.pages.value[index]?.id
    if (!pageId) return
    if (pageId === nav.activePage.value) {
      swipe.settleTo(index)
      return
    }
    nav.handlePageChange(pageId)
  },
})

const navItems = computed(() => nav.pages.value.map((page) => ({ label: page.label })))

function handleNavSelect(index: number) {
  const page = nav.pages.value[index]
  if (!page || page.id === nav.activePage.value) return
  nav.handlePageChange(page.id as PageId)
}

function handleFloatingNavClick(pageId: PageId) {
  // 拖动尾巴的 click 丢掉，否则会把刚吸附到的页又拉回抬手处的 tab
  if (navSlider.shouldSuppressClick()) return
  if (pageId === nav.activePage.value) return
  nav.handlePageChange(pageId)
}

// Theme
watch(isDark, (v) => applyThemeToDocument(v), { immediate: true })

// Lifecycle
function syncWidth() {
  nav.syncPageStageWidth(pageStageRef.value)
  swipe.snapToCurrentPage()
}

onMounted(() => {
  history.setupHistory()
  nav.scheduleConfigBootstrap()
  nav.schedulePageWarmup()
  nav.scheduleAppDataWarmup()
  syncWidth()

  window.addEventListener('resize', syncWidth, { passive: true })

  if (typeof window.ResizeObserver === 'function' && pageStageRef.value) {
    pageStageResizeObserver = new window.ResizeObserver(syncWidth)
    pageStageResizeObserver.observe(pageStageRef.value)
  }

  mediaQuery = window.matchMedia('(prefers-color-scheme: dark)')
  systemPrefersDark.value = mediaQuery.matches
  mediaQueryListener = (event) => {
    systemPrefersDark.value = event.matches
  }
  mediaQuery.addEventListener('change', mediaQueryListener)
})

onUnmounted(() => {
  history.cleanup()
  swipe.cleanup()
  overscroll.cleanup()
  nav.cleanup()

  window.removeEventListener('resize', syncWidth)
  pageStageResizeObserver?.disconnect()
  pageStageResizeObserver = null

  if (mediaQuery && mediaQueryListener) {
    mediaQuery.removeEventListener('change', mediaQueryListener)
  }
})
</script>

<style scoped>
.app-container {
  display: flex;
  flex-direction: column;
  height: 100vh;
  height: 100dvh;
  min-height: 0;
  background: var(--background);
  padding: 0 var(--safe-area-inset-right) 0 var(--safe-area-inset-left);
}

/* 安全区放根节点上：miuix 的 actions/nav 是 position:absolute top:0，
   只给 __row 加 padding-top 的话它们会停在状态栏里被系统图标盖住。 */
.app-top-bar {
  flex: none;
  padding-top: var(--safe-area-inset-top, 0px);
}

.app-top-bar :deep(.m-top-app-bar__row) {
  flex: none;
}

/* actions 是绝对定位浮层（自带 16px 右内边距，高 52px）。版本拆成主版本号 + 构建号多行右对齐，
   并整体限宽 28vw：长构建号在限宽内自动折行，不会向左延伸盖住居中标题。 */
.app-version {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  max-width: 28vw;
  min-width: 0;
  line-height: 1.25;
  text-align: right;
  color: var(--m-color-on-surface-variant-summary);
}

.app-version-build {
  overflow-wrap: anywhere;
}

.main-content {
  flex: 1 1 auto;
  min-height: 0;
  padding: 0;
  overflow: hidden;
  display: flex;
}

.page-stage {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow: hidden;
  touch-action: pan-y;
}

.page-stage--dragging {
  user-select: none;
  -webkit-user-select: none;
  cursor: grabbing;
}

.page-track {
  display: flex;
  height: 100%;
  will-change: transform;
  backface-visibility: hidden;
  -webkit-backface-visibility: hidden;
}

.page-panel {
  flex: 0 0 100%;
  box-sizing: border-box;
  min-width: 0;
  min-height: 0;
  height: 100%;
}

.page-scroll {
  height: 100%;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  /* 底栏（普通/悬浮）都是 fixed 浮层：内容铺到屏幕底、从底栏后面滚过（沉浸），
     滚动区留出底栏高度 + 底部安全区 */
  padding-bottom: calc(5.75rem + var(--safe-area-inset-bottom, 0px));
  -webkit-overflow-scrolling: touch;
  overscroll-behavior-y: none;
  overflow-anchor: none;
  touch-action: pan-y;
}

.page-scroll-content {
  min-height: 100%;
  /* 宽屏收口：内容列居中，避免卡片/表单被拉成满屏长条（手机竖屏够不到上限） */
  max-width: var(--content-max-width, 60rem);
  margin-inline: auto;
}

.page-view {
  min-height: 100%;
  width: 100%;
}

.app-bottom {
  flex: none;
  z-index: 10;
}

/* 普通底栏：固定在底部，毛玻璃背景，内容从底下滚过；底部安全区由它自己垫 */
.app-bottom--docked {
  position: fixed;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 15;
  padding-bottom: var(--safe-area-inset-bottom, 0px);
  background: rgba(255, 255, 255, 0.78);
  -webkit-backdrop-filter: blur(18px) saturate(160%);
  backdrop-filter: blur(18px) saturate(160%);
  box-shadow:
    inset 0 1px 0 rgba(255, 255, 255, 0.45),
    0 -8px 24px var(--shadow);
}

.dark .app-bottom--docked {
  background: rgba(30, 41, 59, 0.78);
  box-shadow:
    inset 0 1px 0 rgba(148, 163, 184, 0.16),
    0 -8px 24px var(--shadow);
}

.app-bottom--docked :deep(.m-navigation-bar) {
  background: transparent;
}

.floating-nav {
  position: fixed;
  left: 50%;
  bottom: calc(var(--safe-area-inset-bottom, 0px) + 12px);
  transform: translateX(-50%);
  width: min(calc(100vw - 32px), 24rem);
  box-sizing: border-box;
  display: flex;
  align-items: stretch;
  padding: 6px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.78);
  -webkit-backdrop-filter: blur(18px) saturate(160%);
  backdrop-filter: blur(18px) saturate(160%);
  box-shadow:
    0 8px 24px var(--shadow),
    inset 0 0 0 1px rgba(255, 255, 255, 0.45);
  touch-action: pan-y;
  z-index: 20;
}

.dark .floating-nav {
  background: rgba(30, 41, 59, 0.78);
  box-shadow:
    0 8px 24px var(--shadow),
    inset 0 0 0 1px rgba(148, 163, 184, 0.18);
}

.floating-nav .nav-thumb {
  position: absolute;
  top: 6px;
  bottom: 6px;
  left: 0;
  z-index: 0;
  border-radius: 999px;
  background: var(--primary-soft);
  box-shadow: inset 0 0 0 1px var(--primary-soft-strong);
  pointer-events: none;
  will-change: transform;
  transition:
    transform 0.26s cubic-bezier(0.25, 1, 0.5, 1),
    width 0.2s ease;
}

.floating-nav--dragging .nav-thumb {
  transition: none;
}

.floating-nav .nav-item {
  position: relative;
  z-index: 1;
  flex: 1 1 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 0.4rem 0;
  background: transparent;
  border: none;
  border-radius: 999px;
  color: var(--text-secondary);
  font-family: inherit;
  cursor: pointer;
  touch-action: manipulation;
  -webkit-tap-highlight-color: transparent;
  user-select: none;
  -webkit-user-select: none;
  transition: color 0.2s ease;
}

.floating-nav .nav-item.active {
  color: var(--primary);
}

.floating-nav .nav-item:active {
  opacity: 0.8;
}

.floating-nav--dragging .nav-item:active {
  opacity: 1;
}

.floating-nav .nav-label {
  display: block;
  margin-top: 0.2rem;
  font-size: 0.7rem;
  font-weight: 500;
  line-height: 1.2;
  white-space: nowrap;
}
</style>
