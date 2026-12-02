<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { Bell, CheckCircle2, Lock, Plug, Save, Send, ShieldCheck, XCircle } from 'lucide-vue-next'
import { api, ApiError } from '../api'
import type { ChannelTestResult, WallboxStatus } from '../types'

const emit = defineEmits<{
  (e: 'auth-changed'): void
  (e: 'settings-saved'): void
}>()

const TIMEZONES = [
  'Europe/Berlin',
  'Europe/Vienna',
  'Europe/Zurich',
  'Europe/Amsterdam',
  'Europe/Brussels',
  'Europe/Paris',
  'Europe/London',
  'UTC',
]

const wallboxForm = reactive({
  wallbox_host: '',
  wallbox_name: 'Gemini Wallbox',
  max_ampere: 16,
  poll_interval_secs: 10,
  timezone: 'Europe/Berlin',
})

const wbSaving = ref(false)
const wbTesting = ref(false)
const wbTestResult = ref<WallboxStatus | null>(null)
const wbMsg = ref<{ ok: boolean; text: string } | null>(null)

const notifForm = reactive({
  notify_on_error: true,
  notify_on_recovery: true,
  notify_on_switch: false,
  webhook_enabled: false,
  webhook_url: '',
  webhook_format: 'generic',
  webhook_secret: '',
  has_webhook_secret: false,
  clear_webhook_secret: false,
  ntfy_enabled: false,
  ntfy_url: 'https://ntfy.sh',
  ntfy_topic: '',
  ntfy_token: '',
  has_ntfy_token: false,
  clear_ntfy_token: false,
  telegram_enabled: false,
  telegram_bot_token: '',
  has_telegram_bot_token: false,
  clear_telegram_bot_token: false,
  telegram_chat_id: '',
})

const notifSaving = ref(false)
const notifTesting = ref(false)
const notifMsg = ref<{ ok: boolean; text: string } | null>(null)
const channelResults = ref<ChannelTestResult[]>([])

const authForm = reactive({
  enabled: false,
  enforcedByEnv: false,
  password: '',
})
const authSaving = ref(false)
const authMsg = ref<{ ok: boolean; text: string } | null>(null)

async function loadAll() {
  try {
    const [s, n] = await Promise.all([api.getSettings(), api.getNotifications()])
    wallboxForm.wallbox_host = s.wallbox_host
    wallboxForm.wallbox_name = s.wallbox_name
    wallboxForm.max_ampere = s.max_ampere
    wallboxForm.poll_interval_secs = s.poll_interval_secs
    wallboxForm.timezone = s.timezone

    authForm.enabled = s.auth_enabled
    authForm.enforcedByEnv = s.auth_enforced_by_env

    notifForm.notify_on_error = n.notify_on_error
    notifForm.notify_on_recovery = n.notify_on_recovery
    notifForm.notify_on_switch = n.notify_on_switch
    notifForm.webhook_enabled = n.webhook_enabled
    notifForm.webhook_url = n.webhook_url
    notifForm.webhook_format = n.webhook_format
    notifForm.has_webhook_secret = n.has_webhook_secret
    notifForm.ntfy_enabled = n.ntfy_enabled
    notifForm.ntfy_url = n.ntfy_url
    notifForm.ntfy_topic = n.ntfy_topic
    notifForm.has_ntfy_token = n.has_ntfy_token
    notifForm.telegram_enabled = n.telegram_enabled
    notifForm.has_telegram_bot_token = n.has_telegram_bot_token
    notifForm.telegram_chat_id = n.telegram_chat_id
  } catch (err) {
    wbMsg.value = {
      ok: false,
      text: err instanceof ApiError ? err.message : 'Einstellungen konnten nicht geladen werden',
    }
  }
}

onMounted(loadAll)

async function saveWallbox() {
  wbSaving.value = true
  wbMsg.value = null
  try {
    await api.updateSettings({ ...wallboxForm })
    wbMsg.value = { ok: true, text: 'Wallbox-Einstellungen gespeichert.' }
    emit('settings-saved')
  } catch (err) {
    wbMsg.value = {
      ok: false,
      text: err instanceof ApiError ? err.message : 'Speichern fehlgeschlagen',
    }
  } finally {
    wbSaving.value = false
  }
}

async function testWallboxConnection() {
  wbTesting.value = true
  wbTestResult.value = null
  wbMsg.value = null
  try {
    const status = await api.testWallbox(wallboxForm.wallbox_host)
    wbTestResult.value = status
    wbMsg.value = { ok: true, text: 'Verbindung zur Wallbox erfolgreich hergestellt!' }
  } catch (err) {
    wbMsg.value = {
      ok: false,
      text: err instanceof ApiError ? err.message : 'Verbindungstest fehlgeschlagen',
    }
  } finally {
    wbTesting.value = false
  }
}

async function saveNotifications() {
  notifSaving.value = true
  notifMsg.value = null
  try {
    const updated = await api.updateNotifications({
      notify_on_error: notifForm.notify_on_error,
      notify_on_recovery: notifForm.notify_on_recovery,
      notify_on_switch: notifForm.notify_on_switch,
      webhook_enabled: notifForm.webhook_enabled,
      webhook_url: notifForm.webhook_url,
      webhook_format: notifForm.webhook_format,
      webhook_secret: notifForm.webhook_secret || null,
      clear_webhook_secret: notifForm.clear_webhook_secret,
      ntfy_enabled: notifForm.ntfy_enabled,
      ntfy_url: notifForm.ntfy_url,
      ntfy_topic: notifForm.ntfy_topic,
      ntfy_token: notifForm.ntfy_token || null,
      clear_ntfy_token: notifForm.clear_ntfy_token,
      telegram_enabled: notifForm.telegram_enabled,
      telegram_bot_token: notifForm.telegram_bot_token || null,
      clear_telegram_bot_token: notifForm.clear_telegram_bot_token,
      telegram_chat_id: notifForm.telegram_chat_id,
    })
    notifForm.has_webhook_secret = updated.has_webhook_secret
    notifForm.webhook_secret = ''
    notifForm.clear_webhook_secret = false
    notifForm.has_ntfy_token = updated.has_ntfy_token
    notifForm.ntfy_token = ''
    notifForm.clear_ntfy_token = false
    notifForm.has_telegram_bot_token = updated.has_telegram_bot_token
    notifForm.telegram_bot_token = ''
    notifForm.clear_telegram_bot_token = false
    notifMsg.value = { ok: true, text: 'Benachrichtigungen gespeichert.' }
  } catch (err) {
    notifMsg.value = {
      ok: false,
      text: err instanceof ApiError ? err.message : 'Speichern fehlgeschlagen',
    }
  } finally {
    notifSaving.value = false
  }
}

async function testChannel(channel?: 'webhook' | 'ntfy' | 'telegram') {
  notifTesting.value = true
  channelResults.value = []
  try {
    await saveNotifications()
    channelResults.value = await api.testNotifications(channel)
  } catch (err) {
    notifMsg.value = {
      ok: false,
      text: err instanceof ApiError ? err.message : 'Test fehlgeschlagen',
    }
  } finally {
    notifTesting.value = false
  }
}

async function savePassword() {
  authSaving.value = true
  authMsg.value = null
  try {
    const res = await api.updatePassword(authForm.enabled, authForm.password || undefined)
    authForm.enabled = res.auth_required
    authForm.password = ''
    authMsg.value = {
      ok: true,
      text: res.auth_required
        ? 'Zugriffsschutz aktiviert bzw. Passwort aktualisiert.'
        : 'Zugriffsschutz deaktiviert.',
    }
    emit('auth-changed')
  } catch (err) {
    authMsg.value = {
      ok: false,
      text: err instanceof ApiError ? err.message : 'Speichern fehlgeschlagen',
    }
  } finally {
    authSaving.value = false
  }
}
</script>

<template>
  <div class="space-y-6">
    <!-- Wallbox Verbindung & Basisdaten -->
    <section
      class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="flex items-center gap-2.5">
        <Plug class="h-5 w-5 text-emerald-600 dark:text-emerald-400" />
        <div>
          <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
            go-eCharger Gemini Verbindung
          </h2>
          <p class="text-xs text-slate-500 dark:text-slate-400">
            Kommunikation über die lokale HTTP API v2 im Heimnetz
          </p>
        </div>
      </div>

      <form class="mt-4 space-y-4" @submit.prevent="saveWallbox">
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div>
            <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
              Wallbox IP-Adresse oder Hostname
            </label>
            <div class="flex gap-2">
              <input
                v-model="wallboxForm.wallbox_host"
                type="text"
                placeholder="z. B. 192.168.178.50"
                class="flex-1 rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
              <button
                type="button"
                :disabled="wbTesting"
                class="rounded-xl border border-slate-300 px-3 py-2 text-xs font-medium hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:hover:bg-slate-800"
                @click="testWallboxConnection"
              >
                {{ wbTesting ? 'Teste…' : 'Testen' }}
              </button>
            </div>
          </div>

          <div>
            <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
              Anzeigename
            </label>
            <input
              v-model="wallboxForm.wallbox_name"
              type="text"
              required
              class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
            />
          </div>

          <div>
            <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
              Maximaler Ladestrom (Sicherheitsgrenze in A)
            </label>
            <input
              v-model.number="wallboxForm.max_ampere"
              type="number"
              min="6"
              max="32"
              class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
            />
          </div>

          <div class="grid grid-cols-2 gap-3">
            <div>
              <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
                Abfrage-Intervall (Sek.)
              </label>
              <input
                v-model.number="wallboxForm.poll_interval_secs"
                type="number"
                min="5"
                max="120"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
            </div>

            <div>
              <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
                Zeitzone
              </label>
              <select
                v-model="wallboxForm.timezone"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              >
                <option v-for="tz in TIMEZONES" :key="tz" :value="tz">{{ tz }}</option>
              </select>
            </div>
          </div>
        </div>

        <div
          v-if="wbTestResult"
          class="rounded-xl border border-emerald-200 bg-emerald-50 p-3.5 text-xs text-emerald-900 dark:border-emerald-800/70 dark:bg-emerald-950/40 dark:text-emerald-200"
        >
          <p class="font-semibold">Wallbox-Details:</p>
          <p class="mt-1">
            Modell: <strong>{{ wbTestResult.model || 'go-eCharger' }}</strong> · Seriennummer:
            <strong>{{ wbTestResult.serial || '–' }}</strong> · Firmware:
            <strong>{{ wbTestResult.firmware || '–' }}</strong> · Hardware-Max:
            <strong>{{ wbTestResult.ama }} A</strong> · Status:
            <strong>{{ wbTestResult.car_label }}</strong>
          </p>
        </div>

        <p
          v-if="wbMsg"
          class="rounded-xl px-3 py-2 text-xs"
          :class="
            wbMsg.ok
              ? 'bg-emerald-50 text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-200'
              : 'bg-rose-50 text-rose-800 dark:bg-rose-950/50 dark:text-rose-200'
          "
        >
          {{ wbMsg.text }}
        </p>

        <div class="flex justify-end">
          <button
            type="submit"
            :disabled="wbSaving"
            class="inline-flex items-center gap-1.5 rounded-xl bg-emerald-600 px-4 py-2 text-xs font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
          >
            <Save class="h-4 w-4" />
            {{ wbSaving ? 'Speichern…' : 'Speichern' }}
          </button>
        </div>
      </form>
    </section>

    <!-- Benachrichtigungen -->
    <section
      class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="flex items-center gap-2.5">
        <Bell class="h-5 w-5 text-blue-600 dark:text-blue-400" />
        <div>
          <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
            Benachrichtigungen
          </h2>
          <p class="text-xs text-slate-500 dark:text-slate-400">
            Webhook (Generisch, Discord, Slack), ntfy und Telegram
          </p>
        </div>
      </div>

      <form class="mt-4 space-y-5" @submit.prevent="saveNotifications">
        <!-- Auslöser -->
        <div class="flex flex-wrap gap-4 rounded-xl bg-slate-50 p-3.5 text-xs dark:bg-slate-950/60">
          <label class="flex items-center gap-2 font-medium">
            <input
              v-model="notifForm.notify_on_error"
              type="checkbox"
              class="h-4 w-4 rounded border-slate-300 text-emerald-600"
            />
            Bei Fehlern / Wallbox offline
          </label>
          <label class="flex items-center gap-2 font-medium">
            <input
              v-model="notifForm.notify_on_recovery"
              type="checkbox"
              class="h-4 w-4 rounded border-slate-300 text-emerald-600"
            />
            Bei Wiederherstellung
          </label>
          <label class="flex items-center gap-2 font-medium">
            <input
              v-model="notifForm.notify_on_switch"
              type="checkbox"
              class="h-4 w-4 rounded border-slate-300 text-emerald-600"
            />
            Bei jedem Zeitplan-Schaltvorgang
          </label>
        </div>

        <!-- Webhook -->
        <div class="rounded-xl border border-slate-200 p-4 dark:border-slate-800">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <label class="flex items-center gap-2 text-sm font-semibold">
              <input
                v-model="notifForm.webhook_enabled"
                type="checkbox"
                class="h-4 w-4 rounded border-slate-300 text-emerald-600"
              />
              Webhook
            </label>
            <button
              type="button"
              :disabled="notifTesting"
              class="inline-flex items-center gap-1 rounded-lg border border-slate-300 px-2.5 py-1 text-xs font-medium hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
              @click="testChannel('webhook')"
            >
              <Send class="h-3 w-3" />
              Test senden
            </button>
          </div>
          <div class="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div>
              <label class="mb-1 block text-xs text-slate-500">Format</label>
              <select
                v-model="notifForm.webhook_format"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-950"
              >
                <option value="generic">Generisch (JSON)</option>
                <option value="discord">Discord</option>
                <option value="slack">Slack</option>
              </select>
            </div>
            <div class="sm:col-span-2">
              <label class="mb-1 block text-xs text-slate-500">Webhook-URL</label>
              <input
                v-model="notifForm.webhook_url"
                type="url"
                placeholder="https://..."
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
          </div>
          <div class="mt-3">
            <div class="mb-1 flex items-center justify-between text-xs text-slate-500">
              <span>Optionales Secret (X-Webhook-Secret / HMAC)</span>
              <label v-if="notifForm.has_webhook_secret" class="flex items-center gap-1 text-rose-600">
                <input v-model="notifForm.clear_webhook_secret" type="checkbox" />
                Gespeichertes Secret löschen
              </label>
            </div>
            <input
              v-model="notifForm.webhook_secret"
              type="password"
              :placeholder="notifForm.has_webhook_secret ? '•••••• (hinterlegt)' : 'Optionales Secret'"
              class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-950"
            />
          </div>
        </div>

        <!-- ntfy -->
        <div class="rounded-xl border border-slate-200 p-4 dark:border-slate-800">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <label class="flex items-center gap-2 text-sm font-semibold">
              <input
                v-model="notifForm.ntfy_enabled"
                type="checkbox"
                class="h-4 w-4 rounded border-slate-300 text-emerald-600"
              />
              ntfy Push
            </label>
            <button
              type="button"
              :disabled="notifTesting"
              class="inline-flex items-center gap-1 rounded-lg border border-slate-300 px-2.5 py-1 text-xs font-medium hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
              @click="testChannel('ntfy')"
            >
              <Send class="h-3 w-3" />
              Test senden
            </button>
          </div>
          <div class="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label class="mb-1 block text-xs text-slate-500">Server-URL</label>
              <input
                v-model="notifForm.ntfy_url"
                type="url"
                placeholder="https://ntfy.sh"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
            <div>
              <label class="mb-1 block text-xs text-slate-500">Topic</label>
              <input
                v-model="notifForm.ntfy_topic"
                type="text"
                placeholder="mein-wallbox-topic"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
          </div>
          <div class="mt-3">
            <div class="mb-1 flex items-center justify-between text-xs text-slate-500">
              <span>Optionales Access-Token</span>
              <label v-if="notifForm.has_ntfy_token" class="flex items-center gap-1 text-rose-600">
                <input v-model="notifForm.clear_ntfy_token" type="checkbox" />
                Token löschen
              </label>
            </div>
            <input
              v-model="notifForm.ntfy_token"
              type="password"
              :placeholder="notifForm.has_ntfy_token ? '•••••• (hinterlegt)' : 'Optionales Bearer-Token'"
              class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-950"
            />
          </div>
        </div>

        <!-- Telegram -->
        <div class="rounded-xl border border-slate-200 p-4 dark:border-slate-800">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <label class="flex items-center gap-2 text-sm font-semibold">
              <input
                v-model="notifForm.telegram_enabled"
                type="checkbox"
                class="h-4 w-4 rounded border-slate-300 text-emerald-600"
              />
              Telegram Bot
            </label>
            <button
              type="button"
              :disabled="notifTesting"
              class="inline-flex items-center gap-1 rounded-lg border border-slate-300 px-2.5 py-1 text-xs font-medium hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
              @click="testChannel('telegram')"
            >
              <Send class="h-3 w-3" />
              Test senden
            </button>
          </div>
          <div class="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <div class="mb-1 flex items-center justify-between text-xs text-slate-500">
                <span>Bot-Token</span>
                <label v-if="notifForm.has_telegram_bot_token" class="flex items-center gap-1 text-rose-600">
                  <input v-model="notifForm.clear_telegram_bot_token" type="checkbox" />
                  Löschen
                </label>
              </div>
              <input
                v-model="notifForm.telegram_bot_token"
                type="password"
                :placeholder="notifForm.has_telegram_bot_token ? '•••••• (hinterlegt)' : '123456:ABC...'"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
            <div>
              <label class="mb-1 block text-xs text-slate-500">Chat-ID</label>
              <input
                v-model="notifForm.telegram_chat_id"
                type="text"
                placeholder="z. B. 123456789"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
          </div>
        </div>

        <!-- Testergebnisse -->
        <div v-if="channelResults.length > 0" class="space-y-1.5">
          <div
            v-for="res in channelResults"
            :key="res.channel"
            class="flex items-center gap-2 rounded-xl px-3 py-2 text-xs"
            :class="
              res.ok
                ? 'bg-emerald-50 text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-200'
                : 'bg-rose-50 text-rose-800 dark:bg-rose-950/50 dark:text-rose-200'
            "
          >
            <CheckCircle2 v-if="res.ok" class="h-4 w-4 shrink-0" />
            <XCircle v-else class="h-4 w-4 shrink-0" />
            <span>
              <strong class="uppercase">{{ res.channel }}:</strong> {{ res.message }}
            </span>
          </div>
        </div>

        <p
          v-if="notifMsg"
          class="rounded-xl px-3 py-2 text-xs"
          :class="
            notifMsg.ok
              ? 'bg-emerald-50 text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-200'
              : 'bg-rose-50 text-rose-800 dark:bg-rose-950/50 dark:text-rose-200'
          "
        >
          {{ notifMsg.text }}
        </p>

        <div class="flex justify-end">
          <button
            type="submit"
            :disabled="notifSaving"
            class="inline-flex items-center gap-1.5 rounded-xl bg-emerald-600 px-4 py-2 text-xs font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
          >
            <Save class="h-4 w-4" />
            {{ notifSaving ? 'Speichern…' : 'Benachrichtigungen speichern' }}
          </button>
        </div>
      </form>
    </section>

    <!-- Zugriffsschutz -->
    <section
      class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="flex items-center gap-2.5">
        <Lock class="h-5 w-5 text-slate-600 dark:text-slate-300" />
        <div>
          <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
            Zugriffsschutz (Optionaler Login)
          </h2>
          <p class="text-xs text-slate-500 dark:text-slate-400">
            Standardmäßig ohne Login im Heimnetz nutzbar; optional mit Passwort oder PIN schützbar.
          </p>
        </div>
      </div>

      <div
        v-if="authForm.enforcedByEnv"
        class="mt-4 flex items-center gap-2 rounded-xl bg-blue-50 px-3.5 py-2.5 text-xs text-blue-800 dark:bg-blue-950/40 dark:text-blue-200"
      >
        <ShieldCheck class="h-4 w-4 shrink-0" />
        <span>
          Passwortschutz ist aktiv und wird über die Umgebungsvariable
          <code>WALLBOX_AUTH_PASSWORD</code> vorgegeben.
        </span>
      </div>

      <form v-else class="mt-4 space-y-4" @submit.prevent="savePassword">
        <label class="flex items-center gap-2 text-xs font-medium">
          <input
            v-model="authForm.enabled"
            type="checkbox"
            class="h-4 w-4 rounded border-slate-300 text-emerald-600"
          />
          Passwortschutz aktivieren
        </label>

        <div v-if="authForm.enabled">
          <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
            Neues Passwort / PIN (mind. 4 Zeichen)
          </label>
          <input
            v-model="authForm.password"
            type="password"
            placeholder="Passwort setzen oder leer lassen zum Beibehalten"
            class="w-full max-w-sm rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
          />
        </div>

        <p
          v-if="authMsg"
          class="rounded-xl px-3 py-2 text-xs"
          :class="
            authMsg.ok
              ? 'bg-emerald-50 text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-200'
              : 'bg-rose-50 text-rose-800 dark:bg-rose-950/50 dark:text-rose-200'
          "
        >
          {{ authMsg.text }}
        </p>

        <button
          type="submit"
          :disabled="authSaving"
          class="inline-flex items-center gap-1.5 rounded-xl bg-slate-900 px-4 py-2 text-xs font-medium text-white hover:bg-slate-800 disabled:opacity-50 dark:bg-slate-100 dark:text-slate-900 dark:hover:bg-slate-200"
        >
          <Save class="h-4 w-4" />
          {{ authSaving ? 'Speichern…' : 'Zugriffsschutz speichern' }}
        </button>
      </form>
    </section>
  </div>
</template>
