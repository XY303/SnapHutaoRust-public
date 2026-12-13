import { createRouter, createWebHashHistory } from 'vue-router';

const routes = [
  { path: '/', name: 'home', component: () => import('../views/HomeView.vue') },
  { path: '/feedback', name: 'feedback', component: () => import('../views/FeedbackView.vue') },
  { path: '/launch-game', name: 'launch-game', component: () => import('../views/LaunchGameView.vue') },
  { path: '/gacha-log', name: 'gacha-log', component: () => import('../views/GachaLogView.vue') },
  { path: '/daily-note', name: 'daily-note', component: () => import('../views/DailyNoteView.vue') },
  { path: '/avatar-property', name: 'avatar-property', component: () => import('../views/AvatarPropertyView.vue') },
  { path: '/wiki-avatar', name: 'wiki-avatar', component: () => import('../views/WikiAvatarView.vue') },
  { path: '/wiki-weapon', name: 'wiki-weapon', component: () => import('../views/WikiWeaponView.vue') },
  { path: '/wiki-monster', name: 'wiki-monster', component: () => import('../views/WikiMonsterView.vue') },
  { path: '/settings', name: 'settings', component: () => import('../views/SettingsView.vue') },
];

export const router = createRouter({
  history: createWebHashHistory(),
  routes,
});
