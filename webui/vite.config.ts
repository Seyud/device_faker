// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

import { resolve } from 'node:path'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'
import { flexGapFallback } from './plugins/flex-gap-fallback.ts'

export default defineConfig({
  plugins: [vue()],
  css: {
    postcss: {
      plugins: [flexGapFallback()],
    },
  },
  resolve: {
    alias: {
      '@': resolve(import.meta.dirname, 'src'),
    },
  },
  build: {
    outDir: '../module/webroot',
    emptyOutDir: true, // 清空目录，避免旧文件堆积
    assetsDir: 'assets',
    // 产物必须能在 Android System WebView 83（Chrome 83）上解析：默认的
    // baseline-widely-available 会保留 ||= / &&= / ??=（需 Chrome 85），入口 chunk
    // 直接 SyntaxError，WebUI 白屏。运行时缺的 API 由 src/polyfills.ts 补。
    target: 'chrome83',
  },
  server: {
    port: 3000,
    host: true,
  },
})
