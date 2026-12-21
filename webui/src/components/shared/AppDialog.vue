<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<!--
  MiuixDialog 的薄包装：只为了给「正在退场的那个遮罩」打一个 is-leaving 标记。
  遮罩进入时被样式强制为恒定不透明（避免 miuix 自带的 opacity 淡入期间透出底下的字），
  所以退场时要靠这个标记让遮罩单独淡出，否则内容先滑走会留下约 200ms 的整屏纯模糊。
-->
<template>
  <MiuixDialog
    :model-value="modelValue"
    :title="title"
    :summary="summary"
    :close-on-click-modal="closeOnClickModal"
    @update:model-value="onUpdate"
    @open="emit('open')"
    @close="emit('close')"
  >
    <template #default="slotProps">
      <slot v-bind="slotProps" />
    </template>
  </MiuixDialog>
</template>

<script setup lang="ts">
import { watch } from 'vue'
import { MiuixDialog } from 'miuix-vue'

const props = withDefaults(
  defineProps<{
    modelValue?: boolean
    title?: string
    summary?: string
    closeOnClickModal?: boolean
  }>(),
  { modelValue: false, title: '', summary: '', closeOnClickModal: true }
)

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  open: []
  close: []
}>()

function onUpdate(value: boolean) {
  emit('update:modelValue', value)
}

watch(
  () => props.modelValue,
  (now, before) => {
    if (!before || now) return
    // 多层弹窗叠着时，后打开的在 DOM 里靠后；取最后一个还没标记的遮罩
    const backdrops = document.querySelectorAll('.m-dialog__backdrop:not(.is-leaving)')
    const top = backdrops[backdrops.length - 1] as HTMLElement | undefined
    top?.classList.add('is-leaving')
  }
)
</script>
