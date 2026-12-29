import { computed, onUnmounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { message } from './thoughts'

export interface CloudSpace {
  deletedAt?: number | null
  pending?: string | null
  thoughts: number
  documents: number
  id: string
  name: string
  paused: boolean
  linked: boolean
  foreign: boolean
  detached: boolean
  rev: number | null
  checked: number | null
  incoming: boolean
  issue: string | null
  changes: number
  conflicts: number
  due: number | null
  running: boolean
  manual: boolean
  blocked: boolean
  reviews: Remote[]
}
export interface Remote { id: string; name: string; deletedAt?: number; rev?: number }
export type Connection = 'idle' | 'checking' | 'online' | 'offline'
export interface Review {
  id: string; title: string; text: string; revision: number
  originalTitle: string | null; original: string | null; originalRevision: number | null
}
export interface CloudState {
  groupName?: string
  recovery?: boolean
  encrypted?: boolean
  members?: { uid: string; label?: string; thisDevice: boolean }[]
  invitation?: string
  detail?: Review
  online?: boolean
  device: { label: string; uid: string; project: string; group: string; spaces: string[] | null } | null
  workspaces: CloudSpace[]
  changed: string[]
  available: Remote[] | null
}
export type Action = 'detachForeign' | 'revokeInvitation' | 'createGroup' | 'upgradeEncryption' | 'members' | 'revokeDevice' | 'recoveryKit' | 'rename' | 'delete' | 'restore' | 'recover' | 'invite' | 'status' | 'connect' | 'disconnect' | 'list' | 'publish' | 'join' | 'pause' | 'resume' | 'run' | 'apply' | 'unlink' | 'acknowledge' | 'all' | 'cancel' | 'compare' | 'copy' | 'original' | 'both'

export function useCloud(active: () => string | undefined, canApply: () => boolean,
    hold: () => Promise<boolean>, release: (changed: string[]) => Promise<void>) {
  const cloud = shallowRef<CloudState>()
  const remotes = shallowRef<Remote[]>()
  const operation = ref<Action>()
  const problem = ref('')
  const connection = ref<Connection>('idle')
  const online = computed(() => connection.value === 'online')
  const connectionError = ref('')
  const remoteActions: Action[] = ['revokeInvitation','createGroup','upgradeEncryption','members','revokeDevice','recoveryKit','connect','list','invite','join','recover','publish','run','all','resume']
  const label = computed(() => {
    const w = cloud.value?.workspaces.find(w => w.id === active())
    if (cloud.value?.device && !online.value) return connection.value === 'offline' ? 'Offline' : 'Checking connection'
    if (problem.value) return 'Sync needs attention'
    if (!w?.linked || w.detached) return 'Local only'
    if (w.paused) return 'Sync paused'
    if (w.running) return 'Syncing…'
    if (w.blocked) return 'Sync needs attention'
    if (w.conflicts) return 'Review copies'
    if (w.incoming) return 'Updates waiting'
    if (w.manual) return online.value ? 'Sync queued' : 'Waiting for connection'
    if (w.issue) return 'Sync delayed'
    if (w.changes || !w.rev) return online.value ? 'Changes pending' : 'Saved offline'
    return 'Saved on device'
  })
  let lastEdit = 0
  let timer: number | undefined
  let stopped = false
  let probe = 0
  let lastCheck = 0
  let failures = 0
  let retryTimer: number | undefined
  let refreshNeeded = false
  let reading = false
  let version = 0
  let detail: Review | undefined
  let members: CloudState['members']
  function update(state: CloudState) {
    const previous = cloud.value
    cloud.value = { ...state, online: online.value, detail, members }
    if (state.device && connection.value === 'idle') void verify()
    if (!state.device && previous?.device) {
      ++probe
      failures = 0
      window.clearTimeout(retryTimer)
      setConnection('idle')
      void signal('network').catch(error => { problem.value = message(error) })
    }
    if (online.value && previous && state.workspaces.some(w => w.issue && !w.blocked &&
      previous.workspaces.find(old => old.id === w.id)?.issue !== w.issue)) void verify()
    window.clearTimeout(timer)
    if (state.workspaces.some(w => w.incoming && w.linked && !w.paused && !w.blocked)) {
      timer = window.setTimeout(applyWhenSafe, Math.max(50, lastEdit + 3500 - Date.now()))
    }
  }
  function applyWhenSafe() {
    if (stopped) return
    if (operation.value || !canApply() || Date.now() - lastEdit < 3500 || detail) {
      timer = window.setTimeout(applyWhenSafe, 1500)
    } else void run('apply')
  }
  const request = (action: Action, id?: string, token?: string) =>
    invoke<CloudState>('cloud',{ action, id, token, online: online.value })
  async function refresh() {
    refreshNeeded = true
    if (reading || operation.value || stopped) return
    reading = true
    refreshNeeded = false
    const expected = version
    try {
      const state = await request('status')
      if (expected === version) update(state)
    } catch (error) { problem.value = message(error) }
    finally {
      reading = false
      if (refreshNeeded) void refresh()
    }
  }
  function setConnection(value: Connection) {
    connection.value = value
    if (cloud.value) cloud.value = { ...cloud.value, online: online.value }
  }
  async function signal(action: 'opened' | 'network', available = online.value) {
    if (active()) await invoke('cloud', { action, id: active(), online: available })
  }
  // The WebView's online flag can disagree with a working corporate proxy.
  // Use it as a reason to check, never as proof of connectivity.
  async function verify(force = false) {
    if (stopped || (!force && connection.value === 'checking')) return
    const ticket = ++probe
    lastCheck = Date.now()
    window.clearTimeout(retryTimer)
    setConnection('checking')
    connectionError.value = ''
    try {
      await signal('network', false)
      await invoke('network_proxy', { action: 'check' })
      if (ticket !== probe || stopped) return
      await signal('opened', true)
      if (ticket !== probe || stopped) return
      setConnection('online')
      failures = 0
    } catch (error) {
      if (ticket !== probe || stopped) return
      setConnection('offline')
      connectionError.value = message(error)
      if (cloud.value?.device) {
        const delay = failures++ === 0 ? 30000 : 600000
        retryTimer = window.setTimeout(() => void verify(), delay)
      }
    }
  }
  function focus() {
    if (!cloud.value?.device) return
    if (online.value && Date.now() - lastCheck >= 600000) void verify()
    else if (online.value) void signal('opened').catch(error => { problem.value = message(error) })
    else if (cloud.value?.device && connection.value === 'offline' && Date.now() - lastCheck >= 60000) void verify()
  }
  function network() {
    if (cloud.value?.device) void verify(true)
  }
  function editing() { lastEdit = Date.now() }
  const listeners = [
    listen('sync-state', () => { void refresh() }),
    listen<string>('sync-error', e => {
      problem.value = e.payload
      if (online.value) void verify()
    }),
  ]
  watch(active, id => { if (id) focus() }, { immediate: true })
  window.addEventListener('focus',focus)
  window.addEventListener('online',network)
  window.addEventListener('offline',network)
  window.addEventListener('input',editing)
  onUnmounted(() => {
    stopped = true
    window.clearTimeout(timer)
    window.clearTimeout(retryTimer)
    window.removeEventListener('focus',focus)
    window.removeEventListener('online',network)
    window.removeEventListener('offline',network)
    window.removeEventListener('input',editing)
    for (const listener of listeners) void listener.then(stop => stop())
  })
  async function run(action: Action, id?: string, token?: string, manual = false) {
    if (action === 'status') {
      detail = undefined
      await refresh()
      return
    }
    if (operation.value || (!online.value && remoteActions.includes(action))) return
    version++
    operation.value = action
    problem.value = ''
    let held = false
    let changed: string[] = []
    try {
      if (action === 'apply' || manual && ['rename','delete','restore','run','all','publish','compare','copy','original','both'].includes(action)) {
        held = await hold()
        if (!held) throw Error('Finish saving your edits before syncing.')
      }
      const state = await request(action,action === 'run' ? active() : id,token)
      if (state.members) members=state.members
      changed = state.changed
      if (action === 'compare') detail = state.detail
      else detail = undefined
      if (state.available) remotes.value = state.available
      if (action === 'disconnect' || action === 'connect' || action === 'createGroup') { remotes.value = undefined; members=undefined }
      if (action === 'join') remotes.value = remotes.value?.filter(r => r.id !== id)
      update(state)
    } catch (error) {
      problem.value = message(error)
      if (remoteActions.includes(action) && (error as { code?: string })?.code === 'network') void verify()
      if (action === 'apply') timer = window.setTimeout(applyWhenSafe, 5000)
    } finally {
      try { if (held || changed.length) await release(changed) }
      finally {
        operation.value = undefined
        if (refreshNeeded) void refresh()
      }
    }
  }
  return { cloud, remotes, operation, problem, label, run, connection, connectionError, verify }
}
