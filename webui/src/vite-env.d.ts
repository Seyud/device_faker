// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly DEV: boolean
  readonly PROD: boolean
  readonly MODE: string
  readonly VITE_DEBUG?: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}

// 仅探测宿主是否提供包信息接口，普通浏览器中该对象可能不存在。
declare var ksu: { getPackagesInfo?: unknown } | undefined

interface ObjectConstructor {
  hasOwn(o: object, v: PropertyKey): boolean
}
