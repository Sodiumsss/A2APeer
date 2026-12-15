<script setup lang="ts">
import { ref, watch } from 'vue'

/** daisyUI modal backed by a native <dialog>. */
defineProps<{ title: string; wide?: boolean }>()
const open = defineModel<boolean>('open', { required: true })
const dialog = ref<HTMLDialogElement>()

watch(open, (v) => {
  if (v) dialog.value?.showModal()
  else dialog.value?.close()
})
</script>

<template>
  <dialog ref="dialog" class="modal" @close="open = false">
    <div class="modal-box" :class="wide ? 'max-w-3xl' : ''">
      <h3 class="font-semibold text-lg mb-4">{{ title }}</h3>
      <slot v-if="open" />
      <div v-if="$slots.actions" class="modal-action">
        <slot name="actions" />
      </div>
    </div>
    <form method="dialog" class="modal-backdrop"><button>close</button></form>
  </dialog>
</template>
