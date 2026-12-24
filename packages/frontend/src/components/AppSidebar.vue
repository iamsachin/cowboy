<template>
  <aside
    class="bg-base-200 h-screen flex flex-col transition-all duration-200 shrink-0"
    :class="collapsed ? 'w-16' : 'w-60'"
  >
    <!-- Header (below traffic light padding) -->
    <div class="p-3 border-b border-base-300" :class="collapsed ? 'flex flex-col items-center gap-2' : 'flex items-center justify-between'">
      <div v-if="!collapsed" class="flex items-center gap-2.5">
        <img src="/cowboy-icon.png" alt="Cowboy" class="w-8 h-8 rounded-lg" />
        <div class="flex flex-col">
          <span class="text-sm font-bold text-primary tracking-tight leading-tight">Cowboy</span>
          <span class="text-[10px] text-base-content/70 font-normal italic leading-tight">Taming wild agents daily</span>
        </div>
      </div>
      <img v-if="collapsed" src="/cowboy-icon.png" alt="Cowboy" class="w-8 h-8 rounded-lg" />
      <button
        class="btn btn-ghost btn-sm btn-square"
        @click="collapsed = !collapsed"
        :aria-label="collapsed ? 'Expand sidebar' : 'Collapse sidebar'"
      >
        <component :is="collapsed ? ChevronRight : ChevronLeft" class="w-4 h-4" />
      </button>
    </div>

    <!-- Navigation -->
    <ul class="menu menu-sm gap-1 pt-2 shrink-0" :class="collapsed ? 'px-0 items-center w-full' : 'px-2'">
      <li v-for="item in navItems" :key="item.path">
        <router-link
          :to="item.path"
          class="flex items-center gap-3"
          :class="{ 'justify-center': collapsed, 'menu-active': isCurrent(item.path) }"
          :aria-current="isCurrent(item.path) ? 'page' : undefined"
          :aria-label="collapsed ? item.label : undefined"
          :title="collapsed ? item.label : undefined"
        >
          <component :is="item.icon" class="w-5 h-5 shrink-0" aria-hidden="true" />
          <span v-if="!collapsed" class="flex-1">{{ item.label }}</span>
        </router-link>
      </li>
    </ul>

    <ActiveConversations :collapsed="collapsed" class="min-h-0 overflow-y-auto" />

    <!-- Spacer -->
    <div class="flex-1"></div>

    <!-- Live Token Rate -->
    <div class="border-t border-base-300">
      <LiveTokenPill :collapsed="collapsed" />
    </div>

    <!-- Connection Status + Theme Toggle Footer -->
    <div class="border-t border-base-300 flex items-center" :class="collapsed ? 'flex-col gap-1 py-1' : ''">
      <ConnectionStatus :collapsed="collapsed" :class="collapsed ? '' : 'flex-1'" />
      <ThemeToggle :vertical="collapsed" :class="collapsed ? '' : 'mr-3'" />
    </div>
  </aside>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import ConnectionStatus from './ConnectionStatus.vue';
import LiveTokenPill from './LiveTokenPill.vue';
import ThemeToggle from './ThemeToggle.vue';
import ActiveConversations from './ActiveConversations.vue';
import {
  LayoutDashboard,
  MessageSquare,
  BarChart3,
  Settings,
  Brain,
  ChevronLeft,
  ChevronRight,
} from 'lucide-vue-next';

const collapsed = ref(localStorage.getItem('sidebar-collapsed') === 'true');

watch(collapsed, (val) => {
  localStorage.setItem('sidebar-collapsed', String(val));
});

const route = useRoute();
const isCurrent = (path: string) => route.path === path || route.path.startsWith(`${path}/`);

const navItems = [
  { path: '/overview', label: 'Overview', icon: LayoutDashboard },
  { path: '/conversations', label: 'Conversations', icon: MessageSquare },
  { path: '/analytics', label: 'Analytics', icon: BarChart3 },
  { path: '/memory', label: 'Memory', icon: Brain },
  { path: '/settings', label: 'Settings', icon: Settings },
];

</script>
