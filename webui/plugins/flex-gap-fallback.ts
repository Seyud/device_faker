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
    Once(root, { Rule }) {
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

        const horizontal = direction.startsWith('row')
        const reversed = direction.endsWith('reverse')
        const mainGap = horizontal ? columnGap : rowGap
        const crossGap = horizontal ? rowGap : columnGap
        // 换行容器只补行间距，避免把每行的第一个元素推离容器边缘。
        const value = wraps ? crossGap : mainGap
        if (!value) return

        const children = wraps ? '> *:not(:last-child)' : '> * + *'
        let side: string
        if (wraps) {
          side = horizontal ? 'bottom' : reversed ? 'left' : 'right'
        } else {
          side = horizontal ? (reversed ? 'right' : 'left') : reversed ? 'bottom' : 'top'
        }

        const fallbacks = []
        for (const selector of rule.selectors) {
          const trimmed = selector.trim()
          if (!trimmed || PSEUDO_ELEMENT.test(trimmed) || UNSAFE_SELECTOR.test(trimmed)) {
            continue
          }

          // 插入 CSS 字符串会丢失来源，Vite 解析资源时需要每条声明的源文件。
          const fallback = new Rule({
            selector: `html.no-flex-gap ${trimmed} ${children}`,
            source: rule.source,
          })
          fallback.append({ prop: `margin-${side}`, value, source: rule.source })
          fallbacks.push(fallback)
        }

        if (fallbacks.length > 0) {
          rule.after(fallbacks)
        }
      })
    },
  }
}
