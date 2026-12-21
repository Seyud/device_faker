<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<!--
  MiuixInput 只渲染 type="text"，数字字段（sdk_int / dpi）需要系统数字键盘，
  这里复用 miuix 的 .m-input 结构与样式，自己放一个 type="number" 的原生输入框。
  浮动 label 不走 motion-v 弹簧，用 CSS 过渡对齐同样的 17px → 10px / -8px 位移。
-->
<template>
  <label class="m-input" :class="{ 'm-input--disabled': disabled }" :style="rootStyle">
    <span class="m-input__content">
      <span
        v-if="label"
        class="m-input__label"
        :class="{ 'm-input__label--floating': hasText }"
        :style="labelStyle"
      >
        {{ label }}
      </span>
      <input
        class="m-input__field"
        type="number"
        inputmode="numeric"
        :value="modelValue"
        :placeholder="label ? undefined : placeholder"
        :min="min"
        :max="max"
        :disabled="disabled"
        :style="fieldStyle"
        @input="onInput"
        @focus="focused = true"
        @blur="focused = false"
      />
    </span>
  </label>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'

const props = defineProps<{
  modelValue: string
  label?: string
  placeholder?: string
  min?: number
  max?: number
  disabled?: boolean
}>()

const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const focused = ref(false)
const hasText = computed(() => props.modelValue.length > 0)

const rootStyle = computed(() => ({
  boxShadow: focused.value ? 'inset 0 0 0 2px var(--m-color-primary)' : undefined,
}))

const labelStyle = computed(() =>
  hasText.value ? { transform: 'translateY(-8px)', fontSize: '10px' } : undefined
)

const fieldStyle = computed(() =>
  hasText.value
    ? { paddingTop: '24px', paddingBottom: '8px' }
    : { paddingTop: '16px', paddingBottom: '16px' }
)

function onInput(event: Event) {
  emit('update:modelValue', (event.target as HTMLInputElement).value)
}
</script>

<style scoped>
.m-input__label {
  transition:
    transform 0.2s ease,
    font-size 0.2s ease;
}
</style>
