<script setup lang="ts">
import { ref } from 'vue'
import { Lock, Zap } from 'lucide-vue-next'
import { api, ApiError } from '../api'

const emit = defineEmits<{
  (e: 'authenticated'): void
}>()

const password = ref('')
const loading = ref(false)
const error = ref('')

async function submit() {
  if (!password.value) return
  loading.value = true
  error.value = ''
  try {
    await api.login(password.value)
    password.value = ''
    emit('authenticated')
  } catch (err) {
    error.value = err instanceof ApiError ? err.message : 'Anmeldung fehlgeschlagen'
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <div class="flex min-h-screen items-center justify-center bg-slate-50 px-4 dark:bg-slate-950">
    <div
      class="w-full max-w-sm rounded-2xl border border-slate-200 bg-white p-6 shadow-sm dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="mb-6 flex items-center gap-3">
        <div
          class="flex h-11 w-11 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
        >
          <Zap class="h-6 w-6" />
        </div>
        <div>
          <h1 class="text-lg font-semibold text-slate-900 dark:text-slate-100">
            Gemini Wallbox
          </h1>
          <p class="text-xs text-slate-500 dark:text-slate-400">
            Zeitplan-Steuerung · Anmeldung
          </p>
        </div>
      </div>

      <form class="space-y-4" @submit.prevent="submit">
        <div>
          <label
            for="login-pw"
            class="mb-1.5 block text-sm font-medium text-slate-700 dark:text-slate-300"
          >
            Passwort
          </label>
          <div class="relative">
            <Lock
              class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-slate-400"
            />
            <input
              id="login-pw"
              v-model="password"
              type="password"
              autofocus
              required
              placeholder="Passwort eingeben"
              class="w-full rounded-xl border border-slate-300 bg-white py-2.5 pr-3 pl-9 text-sm text-slate-900 outline-none focus:border-emerald-500 focus:ring-2 focus:ring-emerald-500/20 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-100"
            />
          </div>
        </div>

        <p
          v-if="error"
          class="rounded-lg bg-rose-50 px-3 py-2 text-xs text-rose-700 dark:bg-rose-950/60 dark:text-rose-300"
        >
          {{ error }}
        </p>

        <button
          type="submit"
          :disabled="loading"
          class="w-full rounded-xl bg-emerald-600 px-4 py-2.5 text-sm font-medium text-white transition hover:bg-emerald-500 disabled:opacity-50"
        >
          {{ loading ? 'Wird geprüft…' : 'Anmelden' }}
        </button>
      </form>
    </div>
  </div>
</template>
