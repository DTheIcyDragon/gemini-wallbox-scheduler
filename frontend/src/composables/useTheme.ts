import { onMounted, ref, watch } from 'vue'

export type ThemeMode = 'system' | 'light' | 'dark'

const STORAGE_KEY = 'wallbox-theme'

export function useTheme() {
  const saved = (localStorage.getItem(STORAGE_KEY) as ThemeMode | null) ?? 'system'
  const theme = ref<ThemeMode>(saved === 'light' || saved === 'dark' ? saved : 'system')

  function applyTheme(mode: ThemeMode) {
    const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches
    const isDark = mode === 'dark' || (mode === 'system' && prefersDark)
    document.documentElement.classList.toggle('dark', isDark)
  }

  function cycleTheme() {
    if (theme.value === 'system') theme.value = 'light'
    else if (theme.value === 'light') theme.value = 'dark'
    else theme.value = 'system'
  }

  watch(
    theme,
    (val) => {
      localStorage.setItem(STORAGE_KEY, val)
      applyTheme(val)
    },
    { immediate: true },
  )

  onMounted(() => {
    const mq = window.matchMedia('(prefers-color-scheme: dark)')
    const handler = () => {
      if (theme.value === 'system') applyTheme('system')
    }
    mq.addEventListener('change', handler)
  })

  return {
    theme,
    cycleTheme,
  }
}
