<!-- Test host: the view with the target of the shell, as the frame passes it. -->
<script lang="ts">
  import { evidence } from "$shell";
  import Viewer from "./Viewer.svelte";
</script>

<div id="evidence"><Viewer target={evidence.target} /></div>
