<script setup lang="ts">
const props = withDefaults(
  defineProps<{
    modelValue: number
    min: number
    max: number
    step?: number
    suffix?: string
    disabled?: boolean
  }>(),
  { step: 1, suffix: '', disabled: false },
)

const emit = defineEmits<{ 'update:modelValue': [value: number] }>()

function clampValue(value: number): number {
  const clamped = Math.min(props.max, Math.max(props.min, value))
  const decimals = (String(props.step).split('.')[1] ?? '').length
  const factor = 10 ** decimals
  return Math.round(clamped * factor) / factor
}

function onRange(event: Event) {
  emit('update:modelValue', Number((event.target as HTMLInputElement).value))
}

function onNumber(event: Event) {
  const raw = Number((event.target as HTMLInputElement).value)
  if (!Number.isFinite(raw)) return
  emit('update:modelValue', clampValue(raw))
}
</script>

<template>
  <div class="slider-field" :class="{ disabled }">
    <input
      class="range"
      type="range"
      :min="min"
      :max="max"
      :step="step"
      :value="modelValue"
      :disabled="disabled"
      :style="{ '--fill': ((modelValue - min) / (max - min)) * 100 + '%' }"
      @input="onRange"
    />
    <div class="number-pill">
      <input
        type="number"
        :min="min"
        :max="max"
        :step="step"
        :value="modelValue"
        :disabled="disabled"
        @change="onNumber"
      />
      <span v-if="suffix" class="number-suffix">{{ suffix }}</span>
    </div>
  </div>
</template>
