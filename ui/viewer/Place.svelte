<!-- The passage of a target in one document state, in the display of its format (ADR 0010):
     page excerpts for PDF and image (or their reading version when the original cannot be
     shown, F-M12, F-M24, M19), the text excerpt, the sheet grid or the slides. Anchors that
     point into the void get a sentence (M05; in the "now" block of an outdated source one per
     anchor, F-M23). -->
<script lang="ts">
  import type { Anchor, DocumentDetails } from "$api";
  import { t, type EvidenceKind } from "$shell";
  import Notice from "./Notice.svelte";
  import PagedView from "./PagedView.svelte";
  import SheetView from "./SheetView.svelte";
  import SlideView from "./SlideView.svelte";
  import TextView from "./TextView.svelte";
  import type { FileState } from "./loader.svelte";
  import { missOf, placeBoxes, type Miss } from "./model/anchors";
  import { intersects } from "./model/geometry";
  import { overlapping } from "./model/text";

  interface Props {
    details: DocumentDetails;
    file: FileState;
    anchors: Anchor[];
    number: number | null;
    kind: EvidenceKind | null;
    quoted: string | null;
    /** `now`: second block of an outdated source, a sentence per anchor into the void. */
    mode: "normal" | "now";
    /** The folder of the file is not reachable (F-M12). */
    folder: string | null;
    /** Anchors of the other sources of the answer in this document (page map). */
    others: Anchor[];
    onretry: () => void;
    ondrawn?: () => void;
  }

  let {
    details,
    file,
    anchors,
    number,
    kind,
    quoted,
    mode,
    folder,
    others,
    onretry,
    ondrawn,
  }: Props = $props();

  const record = $derived(details.record);
  const content = $derived(details.content!);
  const format = $derived(record.format);
  const paged = $derived(format === "pdf" || format === "image");
  const source = $derived(file.type === "ready" ? file.source : null);
  /** Pages the anchors are checked against: those of the bytes, else of the content. */
  const pages = $derived(source ? source.sizes : content.pages);
  const misses = $derived(anchors.map((a) => missOf(a, format, content, pages)));
  const valid = $derived(anchors.filter((_, i) => misses[i] === null));
  const gone = $derived(misses.filter((m): m is Miss => m !== null));
  /** Without a passage, or with none left, the document opens at its start (F-M8, F-M23). */
  const fromStart = $derived(valid.length === 0);

  const boxes = $derived(source ? placeBoxes(valid, content, source.sizes) : []);
  const otherBoxes = $derived(
    others.flatMap((a) => (a.type === "page" ? [{ page: a.page, box: a.bbox }] : [])),
  );

  /** Text recognition (F-M10): every image page, a PDF page with from_ocr. */
  const ocr = $derived.by(() => {
    if (!paged) return null;
    const pageAnchors = valid.filter((a) => a.type === "page");
    const onOcr =
      format === "image" ||
      (anchors.length === 0 ? content.pages.some((p) => p.from_ocr) : false) ||
      pageAnchors.some((a) => a.type === "page" && content.pages[a.page - 1]?.from_ocr);
    if (!onOcr) return null;
    const table = pageAnchors.some(
      (a) =>
        a.type === "page" &&
        content.elements.some(
          (e) =>
            e.kind.type === "table" &&
            e.anchors.some(
              (b) => b.type === "page" && b.page === a.page && intersects(b.bbox, a.bbox),
            ),
        ),
    );
    return table ? "table" : "text";
  });

  function goneText(miss: Miss): string {
    switch (miss.kind) {
      case "page":
        return t("viewer.stale.gonePage", { page: miss.page });
      case "element":
        return t("viewer.stale.goneElement", { element: miss.element + 1 });
      case "sheet":
        return t("viewer.stale.goneSheet", { sheet: miss.sheet });
      case "slide":
        return t("viewer.stale.goneSlide", { slide: miss.slide });
      default:
        return t("viewer.stale.goneVariant");
    }
  }

  const reading = $derived(
    paged &&
      (file.type === "unreachable" ||
        file.type === "tooLarge" ||
        file.type === "notFound" ||
        file.type === "failed" ||
        file.type === "unrenderable"),
  );

  const lockedReason = $derived.by(() => {
    switch (file.type) {
      case "unreachable":
        return t("viewer.unreachable.locked");
      case "tooLarge":
        return t("viewer.tooLarge.locked");
      case "notFound":
        return t("viewer.notInLibrary");
      default:
        return t("viewer.render.locked");
    }
  });

  const sheetAnchors = $derived(
    valid.filter((a): a is Extract<Anchor, { type: "sheet" }> => a.type === "sheet"),
  );
  const slideAnchors = $derived(
    valid.filter((a): a is Extract<Anchor, { type: "slide" }> => a.type === "slide"),
  );
  const paragraphs = $derived(
    new Set(valid.flatMap((a) => (a.type === "paragraph" ? [a.element] : []))),
  );
  const id = $props.id();
</script>

<div class="place">
  {#if gone.length > 0}
    {#if mode === "now"}
      {#each gone as miss, i (i)}
        <p class="gone">{goneText(miss)}</p>
      {/each}
    {:else}
      <Notice title={t("viewer.missing.title")} tone="warning">
        <p>{t("viewer.missing.text")}</p>
        {#if quoted}<blockquote>{quoted}</blockquote>{/if}
      </Notice>
    {/if}
  {/if}

  {#if ocr}
    <Notice title={t("viewer.ocr.title")}>
      <p>{ocr === "table" ? t("viewer.ocr.table") : t("viewer.ocr.text")}</p>
      {#if reading}<p>{t("viewer.ocr.noImage")}</p>{/if}
    </Notice>
  {/if}

  {#if paged}
    {#if source}
      <PagedView
        {source}
        {content}
        {boxes}
        {number}
        {kind}
        {quoted}
        others={otherBoxes}
        whole={fromStart}
        {ondrawn}
      />
    {:else if reading}
      {#if file.type === "unreachable"}
        <Notice
          title={folder ? t("viewer.unreachable.title") : t("viewer.unreachable.fileTitle")}
          tone="warning"
          details={folder ? null : file.error.message}
        >
          <p>
            {folder ? t("viewer.unreachable.folder", { folder }) : t("viewer.unreachable.file")}
          </p>
        </Notice>
      {:else if file.type === "tooLarge"}
        <Notice title={t("viewer.tooLarge.title")}>
          <p>{t("viewer.tooLarge.file", { size: file.size })}</p>
        </Notice>
      {:else if file.type === "notFound"}
        <Notice title={t("viewer.removedTitle")} tone="error">
          <p>{t("viewer.notInLibrary")}</p>
        </Notice>
      {:else if file.type === "failed"}
        <Notice title={t("viewer.render.title")} tone="error" details={file.error.message}>
          <p>{t(`viewer.error.${file.error.kind}`)}</p>
        </Notice>
      {:else if file.type === "unrenderable"}
        <Notice title={t("viewer.render.title")} details={file.detail}>
          <p>{file.reason === "format" ? t("viewer.render.format") : t("viewer.render.file")}</p>
        </Notice>
      {/if}
      <div class="actions">
        {#if file.type === "unreachable" || file.type === "failed"}
          <button
            type="button"
            class="tray"
            onclick={(event) => {
              // The second click of a double click (detail 2) does not check again (M52).
              if (event.detail <= 1) onretry();
            }}>{t("viewer.actions.retry")}</button
          >
        {/if}
        <button type="button" class="tray" aria-disabled="true" aria-describedby="{id}-locked"
          >{t("viewer.actions.wholePage")}</button
        >
        <span class="reason" id="{id}-locked"
          >{t("viewer.actions.lockedReason", { reason: lockedReason })}</span
        >
      </div>
      <h3 class="reading">{t("viewer.readingTitle")}</h3>
      <TextView
        {content}
        marked={overlapping(content, valid)}
        {number}
        {kind}
        byPages={true}
        whole={fromStart}
      />
    {:else}
      <p class="line">{t("viewer.loading")}</p>
    {/if}
  {:else}
    {#if folder}
      <p class="line">{t("viewer.unreachable.textFolder", { folder })}</p>
    {/if}
    {#if format === "xlsx" || format === "xlsb"}
      <SheetView {content} anchors={sheetAnchors} {number} {kind} />
    {:else if format === "pptx"}
      <p class="line">{t("viewer.slides.noPicture")}</p>
      <SlideView {content} anchors={slideAnchors} {number} {kind} />
    {:else}
      <p class="line">
        {format === "markdown"
          ? t("viewer.text.markdown")
          : format === "html"
            ? t("viewer.text.html")
            : t("viewer.text.docx")}
      </p>
      <TextView {content} marked={paragraphs} {number} {kind} byPages={false} whole={fromStart} />
    {/if}
  {/if}
</div>

<style>
  .place {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .gone {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 1px dashed var(--color-field-on-side);
    border-radius: var(--radius-control);
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
  }

  blockquote {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-3);
    border-left: var(--line-strong) solid currentColor;
    font-family: var(--font-read);
    font-size: var(--text-quote);
    line-height: var(--leading-quote);
    font-style: italic;
    overflow-wrap: anywhere;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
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

  .tray[aria-disabled="true"] {
    color: var(--color-text-muted);
    border-style: dashed;
    cursor: default;
  }

  .reason {
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }

  .reading {
    margin: 0;
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    font-weight: 600;
  }

  .line {
    margin: 0;
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }
</style>
