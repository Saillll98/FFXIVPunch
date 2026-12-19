<script setup lang="ts">
import { ref, watch } from "vue";
import { X, ZoomIn } from "lucide-vue-next";

const props = defineProps<{
  open: boolean;
  imageSrc: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "confirm", dataUrl: string): void;
}>();

const canvasRef = ref<HTMLCanvasElement | null>(null);
const scale = ref(1);
const offsetX = ref(0);
const offsetY = ref(0);
const dragging = ref(false);
let dragStartX = 0;
let dragStartY = 0;
let loadedImg: HTMLImageElement | null = null;

function draw() {
  const canvas = canvasRef.value;
  if (!canvas || !loadedImg) return;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const size = canvas.width;
  ctx.clearRect(0, 0, size, size);

  const baseScale = Math.max(size / loadedImg.width, size / loadedImg.height);
  const drawW = loadedImg.width * baseScale * scale.value;
  const drawH = loadedImg.height * baseScale * scale.value;
  const dx = (size - drawW) / 2 + offsetX.value;
  const dy = (size - drawH) / 2 + offsetY.value;

  ctx.save();
  ctx.beginPath();
  ctx.arc(size / 2, size / 2, size / 2, 0, Math.PI * 2);
  ctx.clip();
  ctx.drawImage(loadedImg, dx, dy, drawW, drawH);
  ctx.restore();
}

watch(
  () => [props.open, props.imageSrc] as const,
  ([isOpen, src]) => {
    if (!isOpen || !src) return;
    scale.value = 1;
    offsetX.value = 0;
    offsetY.value = 0;
    const img = new Image();
    img.onload = () => {
      loadedImg = img;
      draw();
    };
    img.src = src;
  }
);

watch([scale, offsetX, offsetY], () => draw());

function onPointerDown(e: PointerEvent) {
  dragging.value = true;
  dragStartX = e.clientX - offsetX.value;
  dragStartY = e.clientY - offsetY.value;
}

function onPointerMove(e: PointerEvent) {
  if (!dragging.value) return;
  offsetX.value = e.clientX - dragStartX;
  offsetY.value = e.clientY - dragStartY;
}

function onPointerUp() {
  dragging.value = false;
}

function handleConfirm() {
  const canvas = canvasRef.value;
  if (!canvas) return;
  const dataUrl = canvas.toDataURL("image/webp", 0.9);
  emit("confirm", dataUrl);
}
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-4 backdrop-blur-sm"
    @click.self="emit('close')"
  >
    <div class="w-full max-w-sm rounded-2xl border border-slate-200 bg-white p-5 shadow-2xl dark:border-slate-700 dark:bg-slate-900">
      <div class="mb-4 flex items-center justify-between">
        <h3 class="text-base font-bold">裁剪角色头像</h3>
        <button
          type="button"
          class="rounded-lg p-1 text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <div class="flex flex-col items-center gap-4">
        <div
          class="relative h-56 w-56 cursor-grab overflow-hidden rounded-full border-2 border-crystal-500 bg-slate-100 shadow-inner active:cursor-grabbing dark:bg-slate-800"
          @pointerdown="onPointerDown"
          @pointermove="onPointerMove"
          @pointerup="onPointerUp"
          @pointerleave="onPointerUp"
        >
          <canvas ref="canvasRef" width="256" height="256" class="h-full w-full" />
        </div>

        <p class="text-xs text-slate-500 dark:text-slate-400">拖拽图片调整位置，滑动下方调节缩放</p>

        <div class="flex w-full items-center gap-2">
          <ZoomIn class="h-4 w-4 text-slate-500" />
          <input
            v-model.number="scale"
            type="range"
            min="1"
            max="3"
            step="0.05"
            class="w-full accent-crystal-600"
          />
          <span class="w-10 text-right font-mono text-xs">{{ scale.toFixed(1) }}x</span>
        </div>
      </div>

      <div class="mt-5 flex justify-end gap-2">
        <button type="button" class="btn-secondary" @click="emit('close')">取消</button>
        <button type="button" class="btn-primary" @click="handleConfirm">使用该头像</button>
      </div>
    </div>
  </div>
</template>
