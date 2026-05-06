<script setup lang="ts">
import { RouterLink, RouterView } from 'vue-router'
</script>

<template>
  <div class="app">
    <nav class="sidebar">
      <h1>OrcaSync</h1>
      <RouterLink to="/">Dashboard</RouterLink>
      <RouterLink to="/providers">Providers</RouterLink>
      <RouterLink to="/profiles">Profiles</RouterLink>
    </nav>
    <main class="content">
      <RouterView />
    </main>
  </div>
</template>

<style scoped>
.app {
  display: grid;
  grid-template-columns: 220px 1fr;
  height: 100vh;
}
.sidebar {
  padding: 1rem;
  border-right: 1px solid #2a2a2a;
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}
.sidebar h1 {
  font-size: 1.25rem;
  margin: 0 0 1rem 0;
}
.sidebar a {
  color: inherit;
  text-decoration: none;
  padding: 0.4rem 0.6rem;
  border-radius: 6px;
}
.sidebar a.router-link-active {
  background: #2a2a2a;
}
.content {
  padding: 1.5rem;
  overflow: auto;
}
</style>
