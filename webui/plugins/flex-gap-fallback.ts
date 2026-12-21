// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

import type { AtRule, Plugin } from 'postcss'

const FLEX_DISPLAY = /^(inline-)?flex$/
const PSEUDO_ELEMENT = /::[a-z-]+$|:before$|:after$/i
const UNSAFE_SELECTOR = /:where\(|:is\(|:not\(/

/**
 * flex `gap` 要 Chrome 84，WebView 83 上整条声明被丢弃、子元素直接贴在一起。
 * 这里为「同一条规则里同时声明 display:flex 和 gap」的规则生成 margin 回退，
 * 挂在 html.no-flex-gap 下——类名由 index.html 里的探测脚本在不支持时才加上，
 * 现代浏览器拿到的 CSS 与现在完全一致。
 *
 * `gap` 无法用 @supports 判断：Chrome 83 支持 grid gap，所以 `@supports (gap: 1px)` 为真；
 * 拿 `inset` 当探针又会误伤 Chrome 84–86（有 flex gap、没 inset）。只能运行时量。
 */
export function flexGapFallback(): Plugin {
  return {
    postcssPlugin: 'flex-gap-fallback',
    Once(root) {
      root.walkRules((rule) => {
        const parent = rule.parent
        if (parent?.type === 'atrule' && /keyframes$/i.test((parent as AtRule).name)) {
          return
        }

        const decls = (rule.nodes ?? []).filter((node) => node.type === 'decl')
        if (
          !decls.some((decl) => decl.prop === 'display' && FLEX_DISPLAY.test(decl.value.trim()))
        ) {
          return
        }

        // 同名声明以最后一条为准
        let rowGap = ''
        let columnGap = ''
        let direction = 'row'
        let wraps = false
        for (const decl of decls) {
          const value = decl.value.trim()
          if (decl.prop === 'gap' || decl.prop === 'grid-gap') {
            const [row, column] = value.split(/\s+/)
            rowGap = row ?? ''
            columnGap = column ?? row ?? ''
          } else if (decl.prop === 'row-gap') {
            rowGap = value
          } else if (decl.prop === 'column-gap') {
            columnGap = value
          } else if (decl.prop === 'flex-direction') {
            direction = value
          } else if (decl.prop === 'flex-wrap') {
            wraps = /wrap/.test(value)
          }
        }

        if (!rowGap && !columnGap) {
          return
        }

        const horizontal = direction.startsWith('row')
        const reversed = direction.endsWith('reverse')
        const mainGap = horizontal ? columnGap : rowGap
        const crossGap = horizontal ? rowGap : columnGap

        const fallbacks: string[] = []
        for (const selector of rule.selectors) {
          const trimmed = selector.trim()
          if (!trimmed || PSEUDO_ELEMENT.test(trimmed) || UNSAFE_SELECTOR.test(trimmed)) {
            continue
          }

          const base = `html.no-flex-gap ${trimmed}`
          if (wraps) {
            // 换行容器里主轴 margin 会把每行第一个元素也推开（单列布局下直接右移溢出），
            // 所以只补行间距：给除最后一个子元素外的所有子元素加外边距。
            if (crossGap) {
              const side = horizontal ? 'bottom' : reversed ? 'left' : 'right'
              fallbacks.push(`${base} > *:not(:last-child) { margin-${side}: ${crossGap} }`)
            }
            continue
          }

          if (mainGap) {
            const side = horizontal ? (reversed ? 'right' : 'left') : reversed ? 'bottom' : 'top'
            fallbacks.push(`${base} > * + * { margin-${side}: ${mainGap} }`)
          }
        }

        if (fallbacks.length > 0) {
          rule.after(fallbacks.join('\n'))
        }
      })
    },
  }
}
