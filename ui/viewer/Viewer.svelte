<!-- Document view below the source list in the evidence column (package M, ADR 0038): the
     passage of the chosen source in the original as excerpts with a page map, or as text,
     grid or slides by format, marked with the source number; says when the passage is
     outdated (two blocks, ADR 0222), the document removed, the original not reachable.
     See README.md. -->
<script lang="ts">
  import { backend, type Anchor } from "$api";
  import {
    evidence,
    Icon,
    libraryStatus,
    sourceState,
    t,
    viewport,
    type SourceState,
    type ViewerTarget,
  } from "$shell";
  import { onDestroy, tick, untrack } from "svelte";
  import Head from "./Head.svelte";
  import Notice from "./Notice.svelte";
  import Place from "./Place.svelte";
  import { DocumentLoader } from "./loader.svelte";
  import { slideCount } from "./model/anchors";
  import { folderOf } from "./model/paths";
  import { firstPassage, holdPassage } from "./render/jump";
  import { size } from "./render/size";

  interface Props {
    /** Document and passage to show; `null` for "no passage chosen yet". */
    target: ViewerTarget | null;
  }

  let { target }: Props = $props();

  /** Set when the first excerpt of a target is drawn, for the measurement of M43. */
  const DRAWN_MARK = "ragoxide-viewer-excerpt";

  const loader = new DocumentLoader();
  onDestroy(() => loader.dispose());

  // Only a new target loads: the loader's own state must not call `show` again (a cancelled
  // load is idle and would start anew, endlessly).
  $effect(() => {
    const document = target?.document;
    if (document) untrack(() => loader.show(document));
  });

  const details = $derived(
    loader.doc.type === "ready" && loader.doc.details.record.id === target?.document
      ? loader.doc.details
      : null,
  );
  const removed = $derived(
    target !== null && loader.id === target.document && loader.doc.type === "removed",
  );
  const failed = $derived(
    loader.id === target?.document && loader.doc.type === "failed" ? loader.doc.error : null,
  );
  const file = $derived(loader.file);
  const source = $derived(
    target?.number == null
      ? null
      : (evidence.sources.find((s) => s.number === target!.number) ?? null),
  );
  const quoted = $derived(source?.chunk.text ?? null);
  const withPassage = $derived(target !== null && target.number !== null);
  /** `document_file.changed` when the bytes came; text formats and refusals have none (F-M13). */
  const fileChanged = $derived(file.type === "ready" ? file.changed : undefined);
  /** Only with a passage (F-M13): a document opened from the library cites nothing. */
  const freshness = $derived<SourceState | null>(
    target && withPassage
      ? fileChanged === undefined
        ? sourceState(target.document, target.contentHash)
        : sourceState(target.document, target.contentHash, fileChanged)
      : null,
  );
  const stale = $derived(details !== null && freshness === "changed");
  /** Neutral sentence without a passage (F-M13). */
  const neutral = $derived(
    details !== null &&
      !withPassage &&
      fileChanged === true &&
      details.record.content_hash !== null,
  );
  const folder = $derived(
    details ? folderOf(details.record.path, libraryStatus.unavailable) : null,
  );
  const others = $derived<Anchor[]>(
    target
      ? evidence.sources
          .filter(
            (s) =>
              s.number !== target!.number &&
              s.chunk.provenance.source.document_id === target!.document,
          )
          .flatMap((s) => s.chunk.provenance.anchors)
      : [],
  );
  const total = $derived.by(() => {
    if (file.type === "ready") return file.source.count;
    const content = details?.content;
    if (!content) return null;
    if (content.format === "pptx") return slideCount(content);
    return content.pages.length || null;
  });
  const states = $derived(
    [
      stale ? t("viewer.announce.stale") : null,
      removed ? t("viewer.announce.removed") : null,
      file.type === "unreachable" ? t("viewer.announce.unreachable") : null,
    ].filter((s): s is string => s !== null),
  );

  // ---------------------------------------------------------------- reloading (F-M14)

  // The library holds another version of the shown document, or none: load anew.
  let seen: { key: string; state: SourceState } | null = null;
  $effect(() => {
    if (!details) return;
    const key = `${details.record.id}|${details.record.content_hash}`;
    const now = sourceState(details.record.id, details.record.content_hash);
    const before = untrack(() => seen);
    seen = { key, state: now };
    if (before?.key !== key || before.state === now) return;
    if (now === "changed" || (now === "removed" && before.state !== "removed")) loader.reload();
  });

  // A running ingestion ends while the document waits for its content.
  let ingesting = false;
  $effect(() => {
    const running = libraryStatus.ingest !== null;
    void libraryStatus.failed;
    const waiting = untrack(() => details !== null && details.content === null);
    if (ingesting && !running && waiting) loader.reload();
    ingesting = running;
  });

  // The folder of the shown document becomes unreachable or reachable again.
  let lastFolder: { id: string; folder: string | null } | null = null;
  $effect(() => {
    if (!details) return;
    const now = { id: details.record.id, folder };
    const before = untrack(() => lastFolder);
    lastFolder = now;
    if (before && before.id === now.id && before.folder !== now.folder) loader.retryFile(true);
  });

  // ------------------------------------------------------------ jump to the passage (M11)

  let body = $state<HTMLElement>();
  let bodyHeight = $state(0);
  let jumped: ViewerTarget | null = null;
  /** Ends holding the passage at the top (render/jump.ts). */
  let release: () => void = () => {};
  $effect(() => {
    const current = target;
    const fileType = file.type;
    if (current !== jumped) release();
    if (!current || current === jumped || !details) return;
    void tick().then(() =>
      requestAnimationFrame(() => {
        if (target !== current || !body || jumped === current) return;
        if (firstPassage(body)) {
          release = holdPassage(body);
          jumped = current;
        } else if (fileType !== "loading") {
          body.scrollTop = 0;
          jumped = current;
        }
      }),
    );
  });
  onDestroy(() => release());

  function excerptDrawn() {
    performance.mark(DRAWN_MARK);
  }

  // Test hooks in the browser with the mock backend only (README, "Testhilfen").
  if (backend.kind === "mock" && typeof window !== "undefined") {
    (globalThis as { __ragoxideViewer?: unknown }).__ragoxideViewer = {
      words: async (page: number) =>
        file.type === "ready" ? ((await file.source.words?.(page)) ?? []) : [],
      sizes: () => (file.type === "ready" ? file.source.sizes : []),
      pdf: async () => {
        const engine = await import("./pdf/engine");
        return { open: engine.openDocuments(), delivered: [...engine.delivered] };
      },
      image: async () => {
        const images = await import("./image/load");
        return { live: images.liveUrls(), decodes: images.decodeCount() };
      },
    };
  }
</script>

{#snippet quote()}
  {#if quoted}
    <figure class="quoted">
      <figcaption>{t("viewer.quoted")}</figcaption>
      <blockquote>{quoted}</blockquote>
    </figure>
  {/if}
{/snippet}

{#if target === null}
  <div class="empty">
    <span class="empty-title">{t("viewer.emptyTitle")}</span>
    <span>{t("viewer.emptyHint")}</span>
  </div>
{:else}
  <section class="viewer" aria-label={t("viewer.label")}>
    <Head
      {target}
      path={details?.record.path ?? null}
      format={details?.record.format ?? null}
      {source}
      {total}
      {removed}
      {states}
    />
    <div
      class="body"
      class:narrow={viewport.mode === "narrow"}
      data-scroll-root
      bind:this={body}
      use:size={(_, h) => (bodyHeight = h)}
      style:--view-height={viewport.mode === "narrow" || bodyHeight === 0
        ? null
        : `${bodyHeight}px`}
    >
      {#if removed}
        <Notice title={t("viewer.removedTitle")} tone="error">
          <p>{t("viewer.removed")}</p>
        </Notice>
        {#if withPassage}{@render quote()}{/if}
      {:else if failed}
        <Notice title={t("viewer.render.title")} tone="error" details={failed.message}>
          <p>{t(`viewer.error.${failed.kind}`)}</p>
        </Notice>
      {:else if !details}
        <p class="line">{t("viewer.loading")}</p>
        {@render quote()}
      {:else}
        {#snippet pending()}
          {@const status = details!.record.status}
          <Notice
            title={status.type === "failed"
              ? t("viewer.pending.failed")
              : t("viewer.pending.title")}
            tone={status.type === "failed" ? "error" : "info"}
            details={status.type === "failed" ? status.message : null}
          >
            <p>
              {status.type === "failed"
                ? t(`viewer.error.${status.kind}`)
                : t("viewer.pending.queued")}
            </p>
          </Notice>
        {/snippet}
        {#if stale}
          <!-- Jump target of an outdated source: the frame, so the warning and the quote show. -->
          <section class="stale" aria-labelledby="viewer-stale" data-jump="">
            <h3 id="viewer-stale">
              <Icon name="warning" size={18} /><span>{t("viewer.stale.label")}</span>
            </h3>
            <section class="block" aria-labelledby="viewer-quoted">
              <h4 id="viewer-quoted">{t("viewer.stale.quoted")}</h4>
              {#if quoted}<blockquote class="dashed">{quoted}</blockquote>{/if}
              <p class="note">{t("viewer.stale.changed")}</p>
            </section>
            <section class="block" aria-labelledby="viewer-now">
              <h4 id="viewer-now">{t("viewer.stale.now")}</h4>
              {#if details.content === null}
                {@render pending()}
              {:else}
                <p class="note">{t("viewer.stale.nowNote")}</p>
                <Place
                  {details}
                  {file}
                  anchors={target.anchors}
                  number={target.number}
                  kind={target.kind}
                  {quoted}
                  mode="now"
                  {folder}
                  {others}
                  onretry={() => loader.retryFile()}
                  ondrawn={excerptDrawn}
                />
              {/if}
            </section>
          </section>
        {:else if details.content === null}
          {@render pending()}
        {:else}
          {#if neutral}<p class="line">{t("viewer.stale.fileChanged")}</p>{/if}
          <Place
            {details}
            {file}
            anchors={target.anchors}
            number={target.number}
            kind={target.kind}
            {quoted}
            mode="normal"
            {folder}
            {others}
            onretry={() => loader.retryFile()}
            ondrawn={excerptDrawn}
          />
        {/if}
      {/if}
    </div>
  </section>
{/if}

<style>
  .empty {
    flex: 1;
    min-height: var(--document-min);
    border: 1px dashed var(--color-field-on-side);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    padding: var(--space-6);
    text-align: center;
    color: var(--color-text-muted);
  }

  .empty-title {
    font-weight: 600;
    color: var(--color-text);
  }

  .viewer {
    flex: 1;
    min-height: 0;
    min-width: 0;
    background: var(--color-side);
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-surface);
    display: flex;
    flex-direction: column;
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow: auto;
    /* The view holds the passage itself (render/jump.ts); anchoring by the browser would
       scroll the box under it, which the hold takes for a scroll from outside. */
    overflow-anchor: none;
    scrollbar-gutter: stable;
    padding: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  /* Narrow: the page scrolls as a whole (ChatView), the view grows with its content. */
  .body.narrow {
    overflow: visible;
  }

  .line,
  .note {
    margin: 0;
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }

  .quoted {
    margin: 0;
  }

  .quoted figcaption {
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
  }

  blockquote {
    margin: var(--space-1) 0 0;
    padding: var(--space-2) var(--space-3);
    background: var(--color-sheet);
    border-left: var(--line-strong) solid var(--color-field-on-side);
    font-family: var(--font-read);
    font-size: var(--text-quote);
    line-height: var(--leading-quote);
    font-style: italic;
    overflow-wrap: anywhere;
  }

  .stale {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-3);
    border: var(--line-strong) solid var(--color-warning-text);
    border-radius: var(--radius-control);
  }

  .stale h3 {
    margin: 0;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    font-weight: 600;
    color: var(--color-warning-text);
  }

  .block {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .block h4 {
    margin: 0;
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    font-weight: 600;
  }

  blockquote.dashed {
    border: 1px dashed var(--color-field-on-side);
    border-radius: var(--radius-control);
  }
</style>
