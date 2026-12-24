<template>
  <router-link
    v-if="name"
    :to="{ name: 'project', params: { name } }"
    class="hover:underline"
    :title="name"
    @click.stop
  >{{ name }}</router-link>
  <span v-else class="text-base-content/70">None</span>
</template>

<script setup lang="ts">
// Clicks stop here: table rows open the conversation, this opens the project
defineProps<{ name: string | null }>();
</script>
