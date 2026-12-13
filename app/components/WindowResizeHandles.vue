<script setup lang="ts">
import { getCurrentWindow } from '@tauri-apps/api/window'

type ResizeDirection = 'East' | 'North' | 'NorthEast' | 'NorthWest' | 'South' | 'SouthEast' | 'SouthWest' | 'West'

const appWindow = getCurrentWindow()
const start = (direction: ResizeDirection) => appWindow.startResizeDragging(direction).catch(() => {})

// In-client resize zones: the window has no decorations, and clicking its native border can
// make it lose focus (which hides it when "Hide when clicking outside" is on).
const handles = [
  { direction: 'South', class: 'inset-x-2 bottom-0 h-1.5 cursor-ns-resize' },
  // The whole title bar drags the window: side resizing starts below it.
  { direction: 'West', class: 'top-12 bottom-0 left-0 w-1.5 cursor-ew-resize' },
  { direction: 'East', class: 'top-12 bottom-0 right-0 w-1.5 cursor-ew-resize' },
  { direction: 'SouthWest', class: 'bottom-0 left-0 size-2 cursor-nesw-resize' },
  { direction: 'SouthEast', class: 'bottom-0 right-0 size-2 cursor-nwse-resize' }
] as const
</script>

<template>
  <div aria-hidden="true" class="pointer-events-none fixed inset-0 z-40">
    <div
      v-for="handle in handles"
      :key="handle.direction"
      class="pointer-events-auto absolute"
      :class="handle.class"
      @pointerdown.stop.prevent="start(handle.direction)"
    />
  </div>
</template>
