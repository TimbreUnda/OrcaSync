import { createRouter, createWebHashHistory } from 'vue-router'
import { getOnboardingDraft } from '../ipc'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    {
      path: '/',
      name: 'welcome',
      component: () => import('../views/WelcomeView.vue'),
      meta: { onboarding: true, entry: true },
    },
    {
      path: '/onboarding/providers',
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
      path: '/onboarding/create',
      name: 'onboarding-create',
      component: () => import('../views/CreateBackupView.vue'),
      meta: { onboarding: true },
    },
    {
      path: '/onboarding/confirm',
      name: 'onboarding-confirm',
      component: () => import('../views/OnboardingConfirmView.vue'),
      meta: { onboarding: true },
    },
    { path: '/dashboard', redirect: '/sync' },
    {
      path: '/sync',
      name: 'sync',
      component: () => import('../views/SyncView.vue'),
    },
    {
      path: '/sync/progress',
      name: 'sync-progress',
      component: () => import('../views/ProgressView.vue'),
    },
    {
      path: '/diff/:kind/:id',
      name: 'diff',
      component: () => import('../views/DiffView.vue'),
      props: true,
    },
    {
      path: '/history',
      name: 'history',
      component: () => import('../views/HistoryView.vue'),
    },
    {
      path: '/settings',
      name: 'settings',
      component: () => import('../views/SettingsView.vue'),
    },
    {
      path: '/upload',
      name: 'upload',
      component: () => import('../views/UploadView.vue'),
    },
    {
      path: '/download',
      name: 'download',
      component: () => import('../views/DownloadView.vue'),
    },
  ],
})

router.beforeEach(async (to) => {
  if (!to.meta.entry) return true
  try {
    const draft = await getOnboardingDraft()
    if (draft.completed_at && draft.config) {
      return { name: 'sync' }
    }
  } catch {
    /* not in tauri */
  }
  return true
})

export default router
