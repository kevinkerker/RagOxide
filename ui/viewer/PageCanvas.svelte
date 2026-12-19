<!-- Draws a part of a page (M14): canvases in bands of at most 16 megapixels with at least
     CSS size × devicePixelRatio pixels. A new drawing replaces the old one only when it is
     done, so a change of scale does not flash; a running one is cancelled. -->
<script lang="ts">
  import type { Rect } from "./model/geometry";
  import { bandsOf, type Band } from "./render/bands";
  import { pixels } from "./render/pixels.svelte";
  import type { PageSource } from "./render/source";

  interface Props {
    source: PageSource;
    page: number;
    clip: Rect;
    /** CSS pixels per page unit. */
    scale: number;
    /** All bands are drawn. */
    ondrawn?: () => void;
    /** A band failed to draw (M19). */
    onerror?: (error: unknown) => void;
  }

  let { source, page, clip, scale, ondrawn, onerror }: Props = $props();

  const bands = $derived(bandsOf(clip, scale, pixels.ratio));
  let pending = 0;

  interface Paint {
    band: Band;
    source: PageSource;
    page: number;
    /** Canvas pixels per page unit. */
    scale: number;
    done: () => void;
    fail: (error: unknown) => void;
  }

  function paint(node: HTMLElement, initial: Paint) {
    let controller: AbortController | null = null;
    function start(params: Paint) {
      controller?.abort();
      const own = new AbortController();
      controller = own;
      const canvas = document.createElement("canvas");
      canvas.width = params.band.width;
      canvas.height = params.band.height;
      canvas.dataset.page = String(params.page);
      params.source
        .draw(params.page, canvas, params.band.clip, params.scale, own.signal)
        .then(() => {
          if (own.signal.aborted) return;
          node.replaceChildren(canvas);
          params.done();
        })
        .catch((error: unknown) => {
          if (own.signal.aborted) return;
          params.fail(error);
        });
    }
    start(initial);
    return {
      update: start,
      destroy: () => controller?.abort(),
    };
  }

  function done() {
    pending -= 1;
    if (pending <= 0) ondrawn?.();
  }

  $effect.pre(() => {
    pending = bands.length;
  });
</script>

<div
  class="drawn"
  style:width="{(clip.right - clip.left) * scale}px"
  style:height="{(clip.bottom - clip.top) * scale}px"
>
  {#each bands as band, i (i)}
    <div
      class="band"
      style:top="{band.top}px"
      style:height="{band.cssHeight}px"
      use:paint={{
        band,
        source,
        page,
        scale: scale * pixels.ratio,
        done,
        fail: (error) => onerror?.(error),
      }}
    ></div>
  {/each}
</div>

<style>
  .drawn {
    position: relative;
    overflow: hidden;
  }

  .band {
    position: absolute;
    left: 0;
    width: 100%;
  }

  .band :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
</style>
