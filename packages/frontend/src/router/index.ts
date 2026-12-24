import { createRouter, createWebHistory } from 'vue-router';

const routes = [
  {
    path: '/',
    redirect: '/overview',
  },
  {
    path: '/overview',
    name: 'overview',
    component: () => import('../pages/OverviewPage.vue'),
  },
  {
    path: '/conversations',
    name: 'conversations',
    component: () => import('../pages/ConversationsPage.vue'),
  },
  {
    path: '/conversations/:id',
    name: 'conversation-detail',
    component: () => import('../pages/ConversationDetailPage.vue'),
  },
  {
    path: '/projects/:name',
    name: 'project',
    component: () => import('../pages/ProjectPage.vue'),
  },
  {
    path: '/analytics',
    name: 'analytics',
    component: () => import('../pages/AnalyticsPage.vue'),
  },
  {
    path: '/memory',
    name: 'memory',
    component: () => import('../pages/MemoryPage.vue'),
  },
  {
    path: '/settings',
    name: 'settings',
    component: () => import('../pages/SettingsPage.vue'),
  },
  {
    path: '/tray-panel',
    name: 'tray-panel',
    component: () => import('../pages/TrayPanelPage.vue'),
  },
  {
    path: '/:pathMatch(.*)*',
    name: 'not-found',
    component: () => import('../pages/NotFoundPage.vue'),
  },
];

export const router = createRouter({
  history: createWebHistory(),
  routes,
});
