<script setup lang="ts">
// A static, deterministic sky. No rendering loop on the writing thread.
let seed = 83
function random() {
  seed = seed * 16807 % 2147483647
  return seed / 2147483647
}
const stars = Array.from({ length: 275 }, () => ({
  x: random() * 1440,
  y: random() * 900,
  r: random() ** 3 * 1.15 + .38,
  opacity: .1 + random() ** 3 * .62,
}))
</script>

<template>
  <div class="sky" aria-hidden="true">
    <svg viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice">
      <circle v-for="(star, i) in stars" :key="i" :cx="star.x" :cy="star.y" :r="star.r" :opacity="star.opacity" fill="#b6d1ff" />
    </svg>
  </div>
</template>

<style scoped>
.sky {
  position: absolute;
  inset: 0;
  pointer-events: none;
  background:
    radial-gradient(ellipse 37% 50% at 36% 36%, #0a81741a, transparent 95%),
    radial-gradient(ellipse 41% 55% at 64% 37%, #5946d423, transparent 95%),
    radial-gradient(ellipse 60% 70% at 50% 31%, #17285166, transparent 97%);
  filter: hue-rotate(var(--shift));
}
svg {
  width: 100%;
  height: 100%;
  mask-image: linear-gradient(#0009, black 32%, #0006 80%, transparent);
}
</style>
