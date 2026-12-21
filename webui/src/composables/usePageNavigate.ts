// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

import { inject, type InjectionKey } from 'vue'
import type { PageId } from '../stores/navigation'

export type PageNavigate = (page: PageId) => void

export const PAGE_NAVIGATE_KEY: InjectionKey<PageNavigate> = Symbol('pageNavigate')

/** 页面内跳转到另一个 tab（外壳在 App.vue 里 provide，走与底栏/滑页同一套切换逻辑） */
export function usePageNavigate(): PageNavigate {
  const navigate = inject(PAGE_NAVIGATE_KEY, null)
  return (page) => navigate?.(page)
}
