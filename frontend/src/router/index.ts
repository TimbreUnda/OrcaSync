import { createRouter, createWebHashHistory } from 'vue-router'
import { getOnboardingDraft } from '../ipc'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    {
      path: '/',
      name: 'onboarding-providers',
      component: () => import('../views/OnboardingProvidersView.vue'),
      meta: { onboarding: true },
    },
    {
      path: '/auth/github',
      name: 'onboarding-auth-github',
      component: () => import('../views/OnboardingAuthGitHubView.vue'),
      meta: { onboarding: true },
    },
    {
      path: '/onboarding/discover',
      name: 'onboarding-discover',
      component: () => import('../views/OnboardingDiscoverView.vue'),
      meta: { onboarding: true },
    },
    {
      path: '/onboarding/confirm',
      name: 'onboarding-confirm',
      component: () => import('../views/OnboardingConfirmView.vue'),
      meta: { onboarding: true },
    },
    {
      path: '/dashboard',
      name: 'dashboard',
      component: () => import('../views/DashboardView.vue'),
    },
  ],
})

// Skip onboarding once it's complete: an explicit deep-link to "/" still
// works as a "start over" path because the user can clear the draft from
// the dashboard, but cold-launches with a finished draft go straight to
// the dashboard.
router.beforeEach(async (to) => {
  if (!to.meta.onboarding) return true
  if (to.name !== 'onboarding-providers') return true
  try {
    const draft = await getOnboardingDraft()
    if (draft.completed_at && draft.config) {
      return { name: 'dashboard' }
    }
  } catch {
    /* running outside Tauri — fall through to onboarding */
  }
  return true
})

export default router
