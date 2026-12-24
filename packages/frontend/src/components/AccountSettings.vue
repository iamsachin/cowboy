<template>
  <div class="py-3 space-y-3">
    <p class="text-xs text-base-content/70">Cowboy found {{ accounts.length }} accounts in your logs. Give them a name and choose what you see.</p>
    <table class="table table-sm">
      <thead>
        <tr><th>View</th><th>Log folder</th><th class="w-24">Opens first</th><th class="w-16">Show</th></tr>
      </thead>
      <tbody>
        <tr v-for="v in list" :key="v.id">
          <td>
            <div class="flex items-center gap-2">
              <AccountMark :id="v.id" :named="v.id === 'all'" />
              <input
                v-if="v.id !== 'all'"
                type="text"
                class="input input-sm w-36"
                maxlength="40"
                :value="v.name"
                :aria-label="`Name of ${v.name}`"
                @change="rename(v, $event.target as HTMLInputElement)"
                @keydown.enter="($event.target as HTMLInputElement).blur()"
              />
            </div>
          </td>
          <td class="text-xs text-base-content/70 break-all">{{ v.id === 'all' ? 'All shown accounts' : v.folder }}</td>
          <td>
            <input
              type="radio"
              name="opens-first"
              class="radio radio-sm radio-primary"
              :aria-label="`Open Cowboy with ${v.name}`"
              :checked="v.opensFirst"
              :disabled="!canOpen(v)"
              @change="save(v, { opensFirst: true })"
            />
          </td>
          <td>
            <input
              type="checkbox"
              class="toggle toggle-sm toggle-primary"
              :aria-label="`Show ${v.name}`"
              :checked="!v.hidden"
              :disabled="views.length === 1 && canOpen(v)"
              @change="save(v, { hidden: !v.hidden })"
            />
          </td>
        </tr>
      </tbody>
    </table>
    <p class="text-xs text-base-content/70">
      A hidden account is left out of Combined and its totals too. Its logs are still read, so nothing is missing when you show it again.
      One view always stays on. The monthly budget is for all shown accounts together.
    </p>
  </div>
</template>

<script setup lang="ts">
import { useAccounts, type AccountView } from '../composables/useAccounts';
import { useToast } from '../composables/useToast';
import AccountMark from './AccountMark.vue';

const { list, accounts, views, change } = useAccounts();
const toast = useToast();

const canOpen = (v: AccountView) => views.value.some((shown) => shown.id === v.id);

async function save(v: AccountView, body: Parameters<typeof change>[1]) {
  try {
    await change(v.id, body);
  } catch {
    list.value = [...list.value.map((a) => ({ ...a }))]; // puts the controls back
    toast.error("Couldn't save the change", 'Your accounts are as they were.', { label: 'Try again', run: () => save(v, body) });
  }
}

function rename(v: AccountView, input: HTMLInputElement) {
  const name = input.value.trim();
  input.value = name || v.name; // an account always has a name
  if (name && name !== v.name) save(v, { name });
}
</script>
