// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

import { reactive } from 'vue'

export interface ConfirmDialogOptions {
  confirmButtonText?: string
  cancelButtonText?: string
  /** Vant 时代的遮罩/弹窗类名，miuix 弹窗不接受，保留字段只为调用方不必改 */
  className?: string
  overlayClass?: string
}

export const confirmDialogState = reactive({
  visible: false,
  title: '',
  message: '',
  confirmButtonText: '',
  cancelButtonText: '',
})

type Resolver = { resolve: () => void; reject: (reason: string) => void }
let pending: Resolver | null = null

/** 取消时以字符串 'cancel' reject，调用方原有的 `if (e === 'cancel') return` 继续成立 */
export function confirmDialog(
  message: string,
  title: string,
  options: ConfirmDialogOptions = {}
): Promise<unknown> {
  // 上一个确认框还没关就被抢占：按取消处理，别让调用方永远挂着
  pending?.reject('cancel')
  pending = null

  confirmDialogState.title = title
  confirmDialogState.message = message
  confirmDialogState.confirmButtonText = options.confirmButtonText ?? ''
  confirmDialogState.cancelButtonText = options.cancelButtonText ?? ''
  confirmDialogState.visible = true

  return new Promise<unknown>((resolve, reject) => {
    pending = {
      resolve: () => resolve(true),
      reject,
    }
  })
}

export function acceptConfirmDialog(): void {
  const resolver = pending
  pending = null
  confirmDialogState.visible = false
  resolver?.resolve()
}

export function dismissConfirmDialog(): void {
  const resolver = pending
  pending = null
  confirmDialogState.visible = false
  resolver?.reject('cancel')
}
