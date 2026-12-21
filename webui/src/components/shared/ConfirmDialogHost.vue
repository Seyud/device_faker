<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <AppDialog
    v-model="confirmDialogState.visible"
    :title="confirmDialogState.title"
    :summary="confirmDialogState.message"
    @close="dismissConfirmDialog"
  >
    <div class="confirm-actions">
      <MiuixButton class="confirm-actions__btn" @click="dismissConfirmDialog">
        {{ confirmDialogState.cancelButtonText || t('common.cancel') }}
      </MiuixButton>
      <MiuixButton class="confirm-actions__btn" type="primary" @click="acceptConfirmDialog">
        {{ confirmDialogState.confirmButtonText || t('common.confirm') }}
      </MiuixButton>
    </div>
  </AppDialog>
</template>

<script setup lang="ts">
import { MiuixButton } from 'miuix-vue'
import AppDialog from './AppDialog.vue'
import { useI18n } from '../../utils/i18n'
import { acceptConfirmDialog, confirmDialogState, dismissConfirmDialog } from '../../utils/dialog'

const { t } = useI18n()
</script>

<style scoped>
.confirm-actions {
  display: flex;
  gap: 0.75rem;
  padding-bottom: 24px;
}

.confirm-actions__btn {
  flex: 1 1 0;
  min-width: 0;
}
</style>
