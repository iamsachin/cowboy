<template>
  <div class="stat bg-base-200 rounded-box min-w-0">
    <div class="stat-title text-xs uppercase tracking-wide">{{ title }}</div>
    <div class="stat-value text-base-content truncate" :title="fullValue">{{ displayValue }}</div>
    <div v-if="trend !== undefined || description" class="stat-desc">
      <template v-if="trend !== undefined && trend !== null">
        <span :class="trendColorClass">
          <component :is="trendIcon" class="w-3 h-3 inline" />
          {{ trendText }}
        </span>
        <span v-if="trendLabel" class="ml-1 text-base-content/70">{{ trendLabel }}</span>
      </template>
      <template v-else>
        {{ description }}
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, toRef } from 'vue';
import type { Component } from 'vue';
import { TrendingUp, TrendingDown, Minus } from 'lucide-vue-next';
import { useAnimatedNumber } from '../composables/useAnimatedNumber';

const props = defineProps<{
  title: string;
  value: string;
  description: string;
  icon: Component;
  trend?: number | null;
  trendLabel?: string;
  rawValue?: number;
  formatter?: (n: number) => string;
  roundAnimation?: boolean;
  /** Exact number, shown on hover when `value` is shortened. */
  fullValue?: string;
  /** Costs: going down is good. Other numbers going up or down is neither. */
  lowerIsBetter?: boolean;
}>();

const numericSource = toRef(() => props.rawValue ?? 0);
const animatedNumber = useAnimatedNumber(numericSource, 600, props.roundAnimation ?? true);

const displayValue = computed(() => {
  if (props.rawValue !== undefined && props.formatter) {
    return props.formatter(animatedNumber.value);
  }
  return props.value;
});

const trendText = computed(() => {
  if (props.trend === null || props.trend === undefined) return '';
  const sign = props.trend > 0 ? '+' : '';
  return `${sign}${Math.round(props.trend)}%`;
});

const trendColorClass = computed(() => {
  if (props.trend === null || props.trend === undefined) return '';
  if (!props.lowerIsBetter || Math.round(props.trend) === 0) return 'text-base-content/70';
  return props.trend > 0 ? 'text-warning' : 'text-success';
});

const trendIcon = computed<Component>(() => {
  if (props.trend !== null && props.trend !== undefined && props.trend > 0) return TrendingUp;
  if (props.trend !== null && props.trend !== undefined && props.trend < 0) return TrendingDown;
  return Minus;
});
</script>
