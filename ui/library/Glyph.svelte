<!-- State signs of the library the shell's icons lack (definition "Symbole"): read or up to
     date (check), waiting or not checked yet (ring), reading (half-filled ring).
     Decorative like the shell's icons, 24px grid, in the text colour; the word next to it
     carries the state. -->
<script lang="ts">
  interface Props {
    name: "check" | "pending" | "busy";
    size?: number;
  }

  let { name, size = 20 }: Props = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
  >{#if name === "check"}<path d="M5 12.5l4.5 4.5L19 7.5" />{:else if name === "busy"}<circle
      cx="12"
      cy="12"
      r="7"
    /><path d="M12 5a7 7 0 0 1 0 14z" fill="currentColor" />{:else}<circle
      cx="12"
      cy="12"
      r="7"
    />{/if}</svg
>
