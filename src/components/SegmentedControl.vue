<script setup lang="ts" generic="T extends string">
withDefaults(
  defineProps<{
    modelValue: T
    options: { label: string; value: T; hint?: string }[]
    size?: 'sm' | 'md'
    disabled?: boolean
  }>(),
  { size: 'md', disabled: false },
)

const emit = defineEmits<{ 'update:modelValue': [value: T] }>()
</script>

<template>
  <div class="segmented" :class="size" role="radiogroup">
    <button
      v-for="opt in options"
      :key="opt.value"
      type="button"
      role="radio"
      class="segmented-item"
      :class="{ active: opt.value === modelValue }"
      :aria-checked="opt.value === modelValue"
      :disabled="disabled"
      :title="opt.hint"
      @click="emit('update:modelValue', opt.value)"
    >
      {{ opt.label }}
    </button>
  </div>
</template>
