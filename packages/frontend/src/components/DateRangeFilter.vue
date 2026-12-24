<template>
  <div class="flex items-center gap-2 flex-wrap">
    <!-- Preset buttons -->
    <div class="join">
      <button
        v-for="p in presets"
        :key="p.value"
        class="join-item btn btn-sm"
        :class="!isCustom && preset === p.value ? 'btn-primary' : 'btn-ghost'"
        :aria-pressed="!isCustom && preset === p.value"
        @click="setPreset(p.value)"
      >
        {{ p.label }}
      </button>
    </div>

    <!-- Custom date picker -->
    <div class="relative">
      <VueDatePicker
        v-model="pickerRange"
        :range="{ partialRange: false }"
        :time-config="{ enableTimePicker: false }"
        :dark="isDark"
        :week-start="1"
        auto-apply
        placeholder="Custom range"
        input-class-name="input input-bordered input-sm w-48 text-xs"
        @update:model-value="onPickerChange"
      />
    </div>

    <!-- Clear custom range indicator -->
    <div v-if="isCustom" class="flex items-center gap-1">
      <button
        class="btn btn-xs btn-primary"
        :aria-label="`${rangeLabel}, clear`"
        @click="setPreset(preset)"
      >
        {{ rangeLabel }}
        <X class="w-3 h-3" aria-hidden="true" />
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { VueDatePicker } from '@vuepic/vue-datepicker';
import '@vuepic/vue-datepicker/dist/main.css';
import { X } from '@lucide/vue';
import { useDateRange } from '../composables/useDateRange';
import type { Preset } from '../composables/useDateRange';
import { useTheme } from '../composables/useTheme';
import { formatDay, formatDayRange, localDay } from '../utils/dates';

const { preset, customFrom, customTo, isCustom, setPreset, setCustomRange } = useDateRange();

const { isDark } = useTheme();

const presets: { value: Preset; label: string }[] = [
  { value: 'today', label: 'Today' },
  { value: '7d', label: '7d' },
  { value: '30d', label: '30d' },
  { value: 'all', label: 'All time' },
];

const rangeLabel = computed(() => {
  if (!customFrom.value || !customTo.value) return '';
  return customFrom.value === customTo.value
    ? `Showing ${formatDay(customFrom.value)} only`
    : formatDayRange(customFrom.value, customTo.value);
});

const pickerRange = ref<Date[] | null>(null);

// Sync picker from custom range state
watch(
  [customFrom, customTo],
  ([from, to]) => {
    if (from && to) {
      pickerRange.value = [new Date(from + 'T00:00:00'), new Date(to + 'T00:00:00')];
    } else {
      pickerRange.value = null;
    }
  },
  { immediate: true }
);

function onPickerChange(dates: Date[] | null) {
  if (dates && dates.length === 2 && dates[0] && dates[1]) {
    setCustomRange(localDay(dates[0]), localDay(dates[1]));
  }
}
</script>
