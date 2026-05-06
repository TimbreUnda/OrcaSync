import { createRouter, createWebHashHistory } from 'vue-router'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    {
      path: '/',
      name: 'onboarding-providers',
      component: () => import('../views/OnboardingProvidersView.vue'),
    },
  ],
})

export default router
