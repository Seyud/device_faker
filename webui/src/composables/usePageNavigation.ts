// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

import { computed, defineAsyncComponent, ref } from 'vue'
import { FileText, House, Settings, Smartphone } from '@lucide/vue'
import AppsPageSkeleton from '../components/apps/AppsPageSkeleton.vue'
import PagePlaceholder from '../components/shared/PagePlaceholder.vue'
import { useAppsStore } from '../stores/apps'
import { useConfigStore } from '../stores/config'
import { useNavigationStore } from '../stores/navigation'
import type { PageId } from '../stores/navigation'
import { useI18n } from '../utils/i18n'
import StatusPage from '../pages/StatusPage.vue'

type AppsPageComponent = (typeof import('../pages/AppsPage.vue'))['default']
type TemplatePageComponent = (typeof import('../pages/TemplatePage.vue'))['default']
type SettingsPageComponent = (typeof import('../pages/SettingsPage.vue'))['default']

export const PAGE_ORDER: PageId[] = ['home', 'templates', 'apps', 'settings']
export const PAGE_INDEX_BY_ID: Record<PageId, number> = {
  home: 0,
  templates: 1,
  apps: 2,
  settings: 3,
}

let appsPageLoader: Promise<AppsPageComponent> | null = null
let templatePageLoader: Promise<TemplatePageComponent> | null = null
let settingsPageLoader: Promise<SettingsPageComponent> | null = null
let idleWarmupTimer: number | null = null
let idleWarmupId: number | null = null
let appDataWarmupTimer: number | null = null
let appDataWarmupId: number | null = null

function preloadAppsPage() {
  if (!appsPageLoader) {
    appsPageLoader = import('../pages/AppsPage.vue')
      .then((m) => m.default)
      .catch((e) => {
        appsPageLoader = null
        throw e
      })
  }
  return appsPageLoader
}

function preloadTemplatePage() {
  if (!templatePageLoader) {
    templatePageLoader = import('../pages/TemplatePage.vue')
      .then((m) => m.default)
      .catch((e) => {
        templatePageLoader = null
        throw e
      })
  }
  return templatePageLoader
}

function preloadSettingsPage() {
  if (!settingsPageLoader) {
    settingsPageLoader = import('../pages/SettingsPage.vue')
      .then((m) => m.default)
      .catch((e) => {
        settingsPageLoader = null
        throw e
      })
  }
  return settingsPageLoader
}

export function usePageNavigation(opts?: {
  isHandlingPopstate?: () => boolean
  animateToPage?: (pageId: PageId) => void
}) {
  const isPopstateActive = opts?.isHandlingPopstate ?? (() => false)
  const animateToPage = opts?.animateToPage
  const configStore = useConfigStore()
  const appsStore = useAppsStore()
  const navigationStore = useNavigationStore()
  const { t } = useI18n()

  const activePage = ref<PageId>('home')
  const renderedPageIds = ref<PageId[]>(['home'])
  const pageStageWidth = ref(window.innerWidth)

  const AsyncAppsPage = defineAsyncComponent({
    loader: preloadAppsPage,
    suspensible: false,
    loadingComponent: AppsPageSkeleton,
    delay: 0,
  })
  const AsyncTemplatePage = defineAsyncComponent<TemplatePageComponent>({
    loader: preloadTemplatePage,
    suspensible: false,
    loadingComponent: PagePlaceholder,
    delay: 0,
  })
  const AsyncSettingsPage = defineAsyncComponent<SettingsPageComponent>({
    loader: preloadSettingsPage,
    suspensible: false,
    loadingComponent: PagePlaceholder,
    delay: 0,
  })

  const pages = computed(() => [
    { id: 'home' as const, label: t('nav.home'), icon: House, component: StatusPage },
    {
      id: 'templates' as const,
      label: t('nav.templates'),
      icon: FileText,
      component: AsyncTemplatePage,
    },
    { id: 'apps' as const, label: t('nav.apps'), icon: Smartphone, component: AsyncAppsPage },
    {
      id: 'settings' as const,
      label: t('nav.settings'),
      icon: Settings,
      component: AsyncSettingsPage,
    },
  ])
  const activePageIndex = computed(() => PAGE_INDEX_BY_ID[activePage.value])
  const versionMainDisplay = computed(() => {
    if (!configStore.moduleMetaReady || !configStore.moduleVersion) return '--'
    const v = configStore.moduleVersion
    const idx = v.indexOf('(')
    return (idx > 0 ? v.substring(0, idx).trim() : v) || '--'
  })
  const versionBuildDisplay = computed(() => {
    if (!configStore.moduleMetaReady || !configStore.moduleVersion) return ''
    const match = configStore.moduleVersion.match(/\((.+)\)/)
    return match ? match[1].trim() : ''
  })

  function markPageAsRendered(pageId: PageId) {
    if (renderedPageIds.value.includes(pageId)) return
    renderedPageIds.value = [...renderedPageIds.value, pageId]
  }

  function shouldRenderPage(pageId: PageId) {
    return renderedPageIds.value.includes(pageId) || activePage.value === pageId
  }

  function syncPageStageWidth(stageRef: HTMLElement | null) {
    const measuredWidth = stageRef?.clientWidth ?? window.innerWidth
    if (measuredWidth > 0) {
      pageStageWidth.value = measuredWidth
    }
  }

  function warmPage(pageId: PageId, options: { includeAppData?: boolean } = {}) {
    if (pageId === 'apps') {
      void preloadAppsPage().catch(() => undefined)
      if (options.includeAppData) {
        void appsStore.ensureUserAppsLoaded()
      }
      return
    }
    if (pageId === 'templates') {
      void preloadTemplatePage().catch(() => undefined)
      return
    }
    if (pageId === 'settings') {
      void preloadSettingsPage().catch(() => undefined)
    }
  }

  function primePage(pageId: PageId) {
    if (pageId === 'home') return
    markPageAsRendered(pageId)
    warmPage(pageId, { includeAppData: pageId === 'apps' })
  }

  function primeNeighborPages(index: number) {
    const prev = PAGE_ORDER[index - 1]
    const next = PAGE_ORDER[index + 1]
    if (prev) {
      markPageAsRendered(prev)
      primePage(prev)
    }
    if (next) {
      markPageAsRendered(next)
      primePage(next)
    }
  }

  function setActivePage(pageId: PageId, options: { skipHistory?: boolean } = {}) {
    if (activePage.value === pageId) return

    markPageAsRendered(pageId)
    activePage.value = pageId
    primePage(pageId)
    navigationStore.setCurrentPage(pageId)
    if (!options.skipHistory && !isPopstateActive()) {
      navigationStore.syncPageHistory(pageId)
    }

    // Animate track to the new page (via swipe composable's CSS transition)
    if (animateToPage) {
      animateToPage(pageId)
    }
  }

  function setActivePageSilent(pageId: PageId) {
    markPageAsRendered(pageId)
    activePage.value = pageId
    primePage(pageId)
    navigationStore.setCurrentPage(pageId)
    navigationStore.syncPageHistory(pageId)
  }

  function handlePageChange(pageId: PageId) {
    setActivePage(pageId)
  }

  function scheduleConfigBootstrap() {
    requestAnimationFrame(() => {
      window.setTimeout(() => {
        void configStore.bootstrap()
      }, 0)
    })
  }

  function schedulePageWarmup() {
    const runWarmup = () => {
      idleWarmupId = null
      idleWarmupTimer = null
      warmPage('templates')
      warmPage('settings')
      warmPage('apps')
    }
    if (typeof window.requestIdleCallback === 'function') {
      idleWarmupId = window.requestIdleCallback(runWarmup, { timeout: 1500 })
      return
    }
    idleWarmupTimer = window.setTimeout(runWarmup, 800)
  }

  function scheduleAppDataWarmup() {
    const runWarmup = () => {
      appDataWarmupId = null
      appDataWarmupTimer = null
      void appsStore.ensureUserAppsLoaded()
    }
    if (typeof window.requestIdleCallback === 'function') {
      appDataWarmupId = window.requestIdleCallback(runWarmup, { timeout: 2500 })
      return
    }
    appDataWarmupTimer = window.setTimeout(runWarmup, 1800)
  }

  function cleanup() {
    if (idleWarmupTimer !== null) window.clearTimeout(idleWarmupTimer)
    if (idleWarmupId !== null && typeof window.cancelIdleCallback === 'function') {
      window.cancelIdleCallback(idleWarmupId)
    }
    if (appDataWarmupTimer !== null) window.clearTimeout(appDataWarmupTimer)
    if (appDataWarmupId !== null && typeof window.cancelIdleCallback === 'function') {
      window.cancelIdleCallback(appDataWarmupId)
    }
  }

  return {
    activePage,
    activePageIndex,
    pages,
    pageStageWidth,
    renderedPageIds,
    versionMainDisplay,
    versionBuildDisplay,
    shouldRenderPage,
    setActivePage,
    setActivePageSilent,
    handlePageChange,
    primeNeighborPages,
    syncPageStageWidth,
    scheduleConfigBootstrap,
    schedulePageWarmup,
    scheduleAppDataWarmup,
    cleanup,
  }
}
