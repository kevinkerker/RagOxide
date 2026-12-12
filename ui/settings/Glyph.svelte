<!-- State signs of the setup the shell's icons lack (definition "Symbole"): done (check),
     current (filled dot), open (ring). Decorative like the shell's icons, 24px grid, in the
     text colour; the word next to it carries the state. -->
<script lang="ts">
  interface Props {
    name: "done" | "current" | "open";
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
  >{#if name === "done"}<path d="M5 12.5l4.5 4.5L19 7.5" />{:else if name === "current"}<circle
      cx="12"
      cy="12"
      r="5"
      fill="currentColor"
      stroke="none"
    />{:else}<circle cx="12" cy="12" r="5" />{/if}</svg
>
