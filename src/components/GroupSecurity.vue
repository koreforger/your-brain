<script setup lang="ts">
import { onUnmounted, ref, watch } from 'vue'
import QRCode from 'qrcode'
import type { Action, CloudState } from '../cloud'
const props=defineProps<{state: CloudState; disabled: boolean}>()
const emit=defineEmits<{run:[action: Action,id?: string,input?: string]}>()
const invitation=ref(''), qr=ref(''), recovery=ref(false), copied=ref(false), problem=ref('')
const revoke=ref(''), recoveryCode=ref('')
let timer:number|undefined
watch(()=>props.state.invitation,async value=>{
  if(!value) return
  invitation.value=value; recovery.value=props.state.recovery===true; copied.value=false
  window.clearTimeout(timer)
  try { qr.value=await QRCode.toDataURL(value,{errorCorrectionLevel:'M',margin:4,width:400}) }
  catch { problem.value='QR generation failed. Copy the invitation to pair instead.' }
  if(!recovery.value) timer=window.setTimeout(clear,600000)
})
function clear(){invitation.value='';qr.value='';copied.value=false;window.clearTimeout(timer)}
async function copy(){try{await navigator.clipboard.writeText(invitation.value);copied.value=true}catch{problem.value='Select the invitation and copy it manually.'}}
function cancelRecovery(){if(recoveryCode.value.trim())emit('run','revokeInvitation',undefined,recoveryCode.value.trim())}
onUnmounted(clear)
</script>
<template>
  <section class="security">
    <p v-if="!state.encrypted">This group uses the old cloud format. Upgrade once to encrypt existing cloud notes and names. Other installations must update the app and rejoin with an encrypted invitation. Sync pauses safely while the upgrade runs.</p>
    <button v-if="!state.encrypted" class="primary" :disabled="disabled" @click="emit('run','upgradeEncryption')">Upgrade cloud encryption</button>
    <template v-else>
      <p>Cloud notes and names are encrypted before upload. Every trusted device can invite another device and update the shared OpenRouter key. Your local notes stay readable without an app lock.</p>
      <p>Keep one group recovery kit in your password manager before disconnecting or replacing your last device.</p>
      <div class="tools">
        <button class="secondary" :disabled="disabled" @click="emit('run','invite')">Invite a device</button>
        <button class="secondary" :disabled="disabled" @click="emit('run','recoveryKit')">Create recovery kit</button>
      </div>
      <div v-if="invitation" class="invitation">
        <strong>{{recovery?'Group recovery kit':'One-time device invitation'}}</strong>
        <p>{{recovery?'Keep this in your password manager. It can reconnect a device even if every other installation is lost. It stays valid until revoked.':'Scan this on Android or paste it into another installation. Use within 10 minutes. Only invite devices you trust with all group notes and the shared AI key.'}}</p>
        <img :src="qr" :alt="recovery?'Private group recovery QR':'Private device invitation QR'" width="280" height="280" />
        <input :value="invitation" type="password" readonly autocomplete="off" aria-label="Private group setup" @focus="($event.target as HTMLInputElement).select()"/>
        <div class="tools"><button class="secondary" @click="copy">{{copied?'Copied':'Copy'}}</button><button class="secondary" @click="clear">Hide</button></div>
      </div>
      <details>
        <summary>Trusted devices</summary>
        <button class="secondary" :disabled="disabled" @click="emit('run','members')">Refresh devices</button>
        <div v-for="member in state.members" :key="member.uid" class="member">
          <span>{{member.label || member.uid}}</span><code>{{member.uid}}</code><span v-if="member.thisDevice">This device</span>
          <button v-else class="secondary" :disabled="disabled" @click="revoke=member.uid">Revoke</button>
        </div>
        <div v-if="revoke" role="alert">
          <p>Revoke {{revoke}}? It will lose Firebase access and its invitations will stop working. This cannot erase notes or encryption keys it already copied. If it was compromised, move to a new group and replace the OpenRouter key.</p>
          <button class="secondary" @click="revoke=''">Cancel</button>
          <button class="primary" :disabled="disabled" @click="emit('run','revokeDevice',undefined,revoke);revoke=''">Revoke access</button>
        </div>
      </details>
      <details>
        <summary>Revoke an invitation or recovery kit</summary>
        <p>Paste the kit or invitation to disable future joins through it.</p>
        <input v-model="recoveryCode" type="password" autocomplete="off" aria-label="Kit to revoke"/>
        <button class="secondary" :disabled="disabled || !recoveryCode.trim()" @click="cancelRecovery">Revoke kit</button>
      </details>
    </template>
    <p v-if="problem" role="alert">{{problem}}</p>
  </section>
</template>
<style scoped>
.security p{font-size:13px;line-height:1.55;color:#b2bdd4}.tools{display:flex;gap:9px;flex-wrap:wrap;margin:10px 0}.invitation{margin:16px 0;padding:14px;background:#0b1020;border-radius:12px}.invitation img{display:block;max-width:100%;height:auto;margin:12px auto}.member{display:flex;gap:10px;align-items:center;padding:8px 0;flex-wrap:wrap}.member code{font-size:11px;overflow-wrap:anywhere}input{width:100%;padding:10px;background:#0b1020;border:1px solid #ffffff30;border-radius:8px;color:#fff}details{margin:16px 0}summary{cursor:pointer;margin-bottom:12px}
</style>
