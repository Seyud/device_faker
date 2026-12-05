<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<template>
  <div class="page-header">
    <h2 class="page-title">{{ t('templates.title') }}</h2>
    <div class="header-toolbar">
      <div class="search-wrapper">
        <Search :size="18" class="search-icon" />
        <input
          v-model="searchQuery"
          type="text"
          class="search-input"
          :placeholder="t('templates.search.placeholder')"
        />
        <button v-if="searchQuery" class="clear-btn" @click="clearSearch">
          <X :size="16" />
        </button>
      </div>
      <div class="header-actions" :class="{ 'vertical-layout': locale === 'en' }">
        <button class="add-btn secondary" @click="emit('open-online')">
          <Download :size="18" />
          {{ t('templates.actions.online') }}
        </button>
        <button class="add-btn" @click="emit('open-create')">
          <Plus :size="18" />
          {{ t('templates.actions.new') }}
        </button>
        <button class="add-btn secondary" @click="emit('open-transfer')">
          <ArrowLeftRight :size="18" />
          {{ t('templates.actions.transfer') }}
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ArrowLeftRight, Plus, Download, Search, X } from '@lucide/vue'
import { toRefs, ref, watch } from 'vue'
import { useI18n } from '../../utils/i18n'

const props = defineProps<{ locale: string }>()
const { locale } = toRefs(props)
const emit = defineEmits<{
  'open-online': []
  'open-create': []
  'open-transfer': []
  search: [string]
}>()

const { t } = useI18n()
const searchQuery = ref('')

function clearSearch() {
  searchQuery.value = ''
  emit('search', '')
}

watch(searchQuery, (value) => {
  emit('search', value)
})
</script>

<style scoped>
.page-header {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  margin-bottom: 0.5rem;
}

.page-title {
  font-size: 1.375rem;
  font-weight: 600;
  color: var(--text);
  line-height: 1.3;
}

.header-toolbar {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  flex-wrap: wrap;
}

.header-actions {
  display: flex;
  gap: 0.375rem;
  flex-shrink: 0;
  flex-wrap: wrap;
}

.header-actions.vertical-layout {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  width: 100%;
  gap: 0.375rem;
}

.header-actions.vertical-layout .add-btn {
  width: 100%;
}

.header-actions.vertical-layout .add-btn:last-child {
  grid-column: 1 / -1;
}

.search-wrapper {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  height: 2.5rem;
  padding: 0 0.75rem;
  background: var(--card-bg);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  flex: 1;
  max-width: 400px;
  min-width: 200px;
  transition:
    border-color 0.2s ease,
    box-shadow 0.2s ease;
}

.search-wrapper:focus-within {
  border-color: var(--primary);
  box-shadow: var(--ring);
}

.search-icon {
  color: var(--text-secondary);
  flex-shrink: 0;
}

.search-input {
  flex: 1;
  border: none;
  background: transparent;
  font-size: 0.875rem;
  color: var(--text);
  outline: none;
  min-width: 0;
}

.search-input::placeholder {
  color: var(--text-secondary);
}

.clear-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  background: var(--surface-muted);
  border: none;
  border-radius: 50%;
  color: var(--text-secondary);
  cursor: pointer;
  transition:
    background-color 0.2s ease,
    color 0.2s ease;
  flex-shrink: 0;
}

.clear-btn:hover {
  background: var(--border);
  color: var(--text);
}

.add-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 0.375rem;
  height: 2.5rem;
  padding: 0 0.875rem;
  min-width: 0;
  background: var(--primary);
  color: white;
  border: 1px solid var(--primary);
  border-radius: var(--radius-sm);
  font-size: 0.8125rem;
  font-weight: 600;
  line-height: 1.1;
  cursor: pointer;
  transition:
    opacity 0.2s ease,
    transform 0.2s ease,
    border-color 0.2s ease,
    color 0.2s ease;
  -webkit-tap-highlight-color: transparent;
  user-select: none;
  -webkit-user-select: none;
  white-space: nowrap;
}

.add-btn :deep(svg) {
  flex-shrink: 0;
}

@media (max-width: 640px) {
  .header-toolbar {
    align-items: stretch;
  }

  .header-actions {
    width: 100%;
  }

  .add-btn {
    flex: 1 1 calc(33.333% - 0.25rem);
    padding-inline: 0.625rem;
  }
}

.add-btn.secondary {
  background: var(--card-bg);
  color: var(--text);
  border-color: var(--border);
}

.add-btn:active {
  opacity: 0.8;
  transform: scale(0.98);
}
</style>
