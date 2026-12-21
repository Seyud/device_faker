<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) 2025-2026 Seyud
  Device Faker: https://github.com/Seyud/device_faker
-->

<!-- 懒加载页面的骨架占位（App.vue 与 usePageNavigation 共用，避免两处各写一份） -->
<template>
  <div class="page-placeholder">
    <span class="page-placeholder__line page-placeholder__line--title" />
    <span class="page-placeholder__line" />
    <span class="page-placeholder__line page-placeholder__line--short" />
  </div>
</template>

<style scoped>
.page-placeholder {
  display: flex;
  flex-direction: column;
  gap: 0.875rem;
  margin: 12px;
  padding: 1.5rem;
  border-radius: var(--m-radius-md);
  background: var(--m-color-surface-container);
}

.page-placeholder__line {
  height: 0.95rem;
  width: 100%;
  border-radius: 999px;
  background: linear-gradient(
    90deg,
    var(--m-color-outline) 25%,
    var(--m-color-surface-container) 50%,
    var(--m-color-outline) 75%
  );
  background-size: 200% 100%;
  animation: page-placeholder-shimmer 1.3s linear infinite;
  opacity: 0.75;
}

.page-placeholder__line--title {
  width: 42%;
  height: 1.2rem;
}

.page-placeholder__line--short {
  width: 65%;
}

@keyframes page-placeholder-shimmer {
  from {
    background-position: -200% 0;
  }

  to {
    background-position: 200% 0;
  }
}
</style>
