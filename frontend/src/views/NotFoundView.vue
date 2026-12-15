<template>
  <div class="flex flex-col items-center gap-3 py-20">
    <div class="text-5xl font-bold opacity-30">404</div>
    <p class="opacity-70">{{ $t('notFound') }}</p>
    <RouterLink to="/" class="btn btn-sm">{{ $t('common.back') }}</RouterLink>
  </div>
</template>
