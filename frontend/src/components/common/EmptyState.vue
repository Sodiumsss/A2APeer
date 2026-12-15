<script setup lang="ts">
defineProps<{ text: string }>()
</script>

<template>
  <div class="text-center text-sm opacity-60 py-6">
    <slot>{{ text }}</slot>
  </div>
</template>
