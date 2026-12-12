<!-- Head of the document view (M07 to M09): file name in full, heading path of the source,
     format with page, slide or sheet, "Fundstelle n von m" with previous and next, "Datei
     öffnen" and "Im Ordner zeigen", "Zur Antwort" in the narrow layout. The status region
     announces a new target politely (M54). No class "head" and no h2 here (F-M20). -->
<script lang="ts">
  import { backend, isCancelled, type Anchor, type DocumentFormat } from "$api";
  import { evidence, Icon, t, viewport, type EvidenceSource, type ViewerTarget } from "$shell";

  interface Props {
    target: ViewerTarget;
    path: string | null;
    format: DocumentFormat | null;
    source: EvidenceSource | null;
    /** Pages of the document (bytes, else content); slides of a presentation. */
    total: number | null;
    removed: boolean;
    /** State words for the announcement: outdated, not reachable. */
    states: string[];
  }

  let { target, path, format, source, total, removed, states }: Props = $props();

  const name = $derived(
    (path ?? source?.chunk.provenance.source.path ?? "").split(/[\\/]/).pop() ?? "",
  );
  const headingPath = $derived(source?.chunk.provenance.heading_path.filter((h) => h !== "") ?? []);
  const index = $derived(
    target.number === null ? -1 : evidence.sources.findIndex((s) => s.number === target.number),
  );
  const first = $derived<Anchor | undefined>(target.anchors[0]);

  const where = $derived.by(() => {
    if (!first) return null;
    if (first.type === "page")
      return t("viewer.where.page", { page: first.page, total: total ?? first.page });
    if (first.type === "slide")
      return t("viewer.where.slide", { slide: first.slide, total: total ?? first.slide });
    if (first.type === "sheet") return t("viewer.where.sheet", { sheet: first.sheet });
    return null;
  });

  const announcement = $derived.by(() => {
    const parts: string[] = [];
    if (first?.type === "page") parts.push(t("viewer.announce.page", { page: first.page }));
    else if (first?.type === "slide")
      parts.push(t("viewer.announce.slide", { slide: first.slide }));
    else if (first?.type === "sheet")
      parts.push(t("viewer.announce.sheet", { sheet: first.sheet }));
    else if (first?.type === "paragraph")
      parts.push(t("viewer.announce.paragraph", { element: first.element + 1 }));
    return [...parts, ...states].join(", ");
  });

  function step(delta: number) {
    const next = evidence.sources[index + delta];
    if (next) evidence.select(next.number);
  }

  // "Datei öffnen" and "Im Ordner zeigen": one call at a time (M52), a refusal as a
  // sentence at the button (M08).
  let busy = $state<"open" | "reveal" | null>(null);
  let refused = $state<{ action: "open" | "reveal"; text: string } | null>(null);

  async function run(event: MouseEvent, action: "open" | "reveal") {
    // The second click of a double click (detail 2) does not call again.
    if (busy || event.detail > 1) return;
    busy = action;
    refused = null;
    try {
      if (action === "open") await backend.api.open_document({ id: target.document });
      else await backend.api.reveal_document({ id: target.document });
    } catch (error) {
      if (!isCancelled(error)) {
        const kind = (error as { kind?: string }).kind ?? "unknown";
        refused = { action, text: t(`viewer.error.${kind}`) };
      }
    } finally {
      busy = null;
    }
  }

  // A new target clears an old refusal.
  $effect(() => {
    void target.document;
    refused = null;
  });
</script>

<header class="top">
  <div class="title">
    <span class="name">{name}</span>
    {#if headingPath.length > 0}
      <span class="path">{headingPath.join(" › ")}</span>
    {/if}
    <span class="sub">
      {#if format}{t(`viewer.format.${format}`)}{/if}{#if where}&nbsp;· {where}{/if}
      {#if target.kind === "found"}<span class="unverified">{t("viewer.unverified")}</span>{/if}
    </span>
  </div>
  <div class="tools">
    <span class="status" role="status">
      {#if index >= 0}<span class="position"
          >{t("viewer.position", { current: index + 1, total: evidence.sources.length })}</span
        >{/if}<span class="sr-only">{announcement ? `, ${announcement}` : ""}</span>
    </span>
    {#if index >= 0}
      <button
        type="button"
        class="tray square"
        aria-label={t("viewer.previous")}
        disabled={index <= 0}
        onclick={() => step(-1)}><Icon name="previous" size={18} strokeWidth={2} /></button
      >
      <button
        type="button"
        class="tray square"
        aria-label={t("viewer.next")}
        disabled={index >= evidence.sources.length - 1}
        onclick={() => step(1)}><Icon name="next" size={18} strokeWidth={2} /></button
      >
    {/if}
  </div>
  {#if !removed || viewport.mode === "narrow"}
    <div class="actions">
      {#if !removed}
        <span class="action">
          <button
            type="button"
            class="tray"
            aria-busy={busy === "open"}
            onclick={(event) => run(event, "open")}>{t("viewer.actions.open")}</button
          >
          {#if refused?.action === "open"}<span class="refused">{refused.text}</span>{/if}
        </span>
        <span class="action">
          <button
            type="button"
            class="tray"
            aria-busy={busy === "reveal"}
            onclick={(event) => run(event, "reveal")}>{t("viewer.actions.reveal")}</button
          >
          {#if refused?.action === "reveal"}<span class="refused">{refused.text}</span>{/if}
        </span>
      {/if}
      {#if viewport.mode === "narrow"}
        <button type="button" class="tray" onclick={() => evidence.backToAnswer()}
          >{t("viewer.backToAnswer")}</button
        >
      {/if}
    </div>
  {/if}
</header>

<style>
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--color-hairline);
  }

  .title {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .path,
  .sub {
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }

  .unverified {
    margin-left: var(--space-2);
    padding: 0 var(--space-1);
    border: 1px dashed var(--color-accent-text);
    border-radius: var(--radius-mark);
    color: var(--color-accent-text);
  }

  .tools {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .status {
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
    white-space: nowrap;
    margin-right: var(--space-1);
  }

  .actions {
    flex: 1 1 100%;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .action {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .refused {
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-danger-text);
    overflow-wrap: anywhere;
  }

  .tray {
    min-height: var(--target);
    min-width: var(--target);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-tray-border);
    border-radius: var(--radius-control);
    background: var(--color-side);
    color: var(--color-text);
    font: inherit;
    cursor: pointer;
  }

  .square {
    padding: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .tray:disabled {
    color: var(--color-text-muted);
    cursor: default;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
