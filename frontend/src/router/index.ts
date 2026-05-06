import { createRouter, createWebHashHistory } from 'vue-router'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'dashboard', component: () => import('../views/DashboardView.vue') },
    { path: '/providers', name: 'providers', component: () => import('../views/ProvidersView.vue') },
    { path: '/profiles', name: 'profiles', component: () => import('../views/ProfilesView.vue') },
  ],
})

export default router
