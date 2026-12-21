// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

// eslint-disable-next-line @typescript-eslint/no-explicit-any
if (!(Object as any).hasOwn) {
  Object.defineProperty(Object, 'hasOwn', {
    value(object: unknown, property: PropertyKey) {
      if (object == null) {
        throw new TypeError('Cannot convert undefined or null to object')
      }
      return Object.prototype.hasOwnProperty.call(Object(object), property)
    },
    configurable: true,
    enumerable: false,
    writable: true,
  })
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
if (!(String.prototype as any).replaceAll) {
  Object.defineProperty(String.prototype, 'replaceAll', {
    value(
      this: string,
      search: string | RegExp,
      replacement: string | ((substring: string, ...args: unknown[]) => string)
    ) {
      if (search instanceof RegExp) {
        if (!search.global) {
          throw new TypeError('replaceAll must be called with a global RegExp')
        }
        return this.replace(search, replacement as string)
      }

      const pattern = new RegExp(search.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'g')
      return this.replace(pattern, replacement as string)
    },
    configurable: true,
    enumerable: false,
    writable: true,
  })
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
if (!(Array.prototype as any).at) {
  Object.defineProperty(Array.prototype, 'at', {
    value(this: unknown[], index: number) {
      const position = Math.trunc(Number(index)) || 0
      const target = position < 0 ? this.length + position : position
      return target < 0 || target >= this.length ? undefined : this[target]
    },
    configurable: true,
    enumerable: false,
    writable: true,
  })
}
