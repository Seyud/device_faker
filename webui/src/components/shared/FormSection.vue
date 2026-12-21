<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<!--
  miuix-vue 没有折叠面板（Collapse），表单分组用这个本地组件顶上：
  标题行沿用 miuix 的 subtitle 字重与 onBackgroundVariant 颜色，展开态只切 v-show。
-->
<template>
  <section class="form-section">
    <button
      type="button"
      class="form-section__header"
      :aria-expanded="open ? 'true' : 'false'"
      @click="open = !open"
    >
      <span class="form-section__title">{{ title }}</span>
      <ChevronDown :size="16" :class="['form-section__arrow', { 'is-open': open }]" />
    </button>
    <div v-show="open" class="form-section__body">
      <slot />
    </div>
  </section>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { ChevronDown } from '@lucide/vue'

const props = withDefaults(
  defineProps<{
    title: string
    defaultOpen?: boolean
  }>(),
  { defaultOpen: false }
)

const open = ref(props.defaultOpen)
</script>

<style scoped>
.form-section {
  display: flex;
  flex-direction: column;
}

.form-section__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
  padding: 0.75rem 0.25rem;
  border: 0;
  background: transparent;
  color: var(--m-color-on-background-variant);
  font-family: inherit;
  font-size: 0.875rem;
  font-weight: 700;
  text-align: left;
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
}

.form-section__arrow {
  flex-shrink: 0;
  transition: transform 0.2s ease;
}

.form-section__arrow.is-open {
  transform: rotate(180deg);
}

.form-section__body {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding-bottom: 0.5rem;
}
</style>
