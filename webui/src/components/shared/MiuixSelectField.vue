<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<!--
  BaseSelect 的 miuix 版：值语义（string | number）不变，内部换算成
  MiuixDropdownPreference 的下标模型，调用方只需换组件名。
-->
<template>
  <MiuixDropdownPreference
    :model-value="selectedIndex"
    :items="items"
    :title="title"
    :summary="summary"
    :disabled="disabled"
    :aria-label="ariaLabel"
    @update:model-value="onSelect"
  />
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { MiuixDropdownPreference } from 'miuix-vue'

interface SelectOption {
  label: string
  value: string | number
}

const props = defineProps<{
  modelValue: string | number
  options: SelectOption[]
  ariaLabel?: string
  title?: string
  summary?: string
  disabled?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [string | number]
  change: [string | number]
}>()

const selectedIndex = computed(() => {
  const index = props.options.findIndex((option) => option.value === props.modelValue)
  return index < 0 ? 0 : index
})

const items = computed(() => props.options.map((option) => ({ text: option.label })))

function onSelect(index: number) {
  const option = props.options[index]
  if (!option || option.value === props.modelValue) return
  emit('update:modelValue', option.value)
  emit('change', option.value)
}
</script>
