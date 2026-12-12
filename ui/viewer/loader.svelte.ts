// Loading of the document on display (F-M14): entry and content from `get_document`, the
// bytes of PDF and image from `document_file` (F-M9, F-M24), opened as page source. The
// last document stays loaded; answers to a target that no longer applies are dropped; at
// most one source is open, the previous one is released.
import {
  backend,
  isApiError,
  isCancelled,
  type ApiError,
  type DocumentDetails,
  type DocumentId,
} from "$api";
import { tooLarge } from "./model/limits";
import { openSource, UnsupportedError, type PageSource } from "./render/source";

export type DocState =
  | { type: "idle" }
  | { type: "loading" }
  | { type: "removed" }
  | { type: "failed"; error: ApiError }
  | { type: "ready"; details: DocumentDetails };

export type FileState =
  /** No bytes needed: text format, no content, removed. */
  | { type: "none" }
  | { type: "loading" }
  | { type: "ready"; source: PageSource; changed: boolean }
  /** Over the limit of F-M24, `size` in MB. */
  | { type: "tooLarge"; size: number }
  /** `document_file` refused with `io` (F-M12). */
  | { type: "unreachable"; error: ApiError }
  /** `document_file` refused with `not_found`: no longer in the library scope (M39). */
  | { type: "notFound"; error: ApiError }
  | { type: "failed"; error: ApiError }
  /** The bytes came but cannot be drawn (M19): `format` for unknown image bytes. */
  | { type: "unrenderable"; reason: "file" | "format"; detail: string };

/** Turns anything thrown into an `ApiError` for the sentence and "Details". */
function asApiError(error: unknown): ApiError {
  if (isApiError(error)) return error;
  return { kind: "io", message: error instanceof Error ? error.message : String(error) };
}

export class DocumentLoader {
  doc = $state<DocState>({ type: "idle" });
  file = $state<FileState>({ type: "none" });
  /** The document of the last `show`. */
  id = $state<DocumentId | null>(null);
  #token = 0;
  /** Token of the `document_file` call on its way, `null` if none. */
  #inFlight: number | null = null;

  /** Shows `id`; the same document stays as it is (F-M14). */
  show(id: DocumentId): void {
    if (id === this.id && this.doc.type !== "idle" && this.doc.type !== "failed") return;
    void this.load(id);
  }

  /** Loads the document again: its state in the library changed (F-M14). */
  reload(): void {
    if (this.id !== null) void this.load(this.id);
  }

  /**
   * "Erneut prüfen" and a folder that comes or goes: only the bytes again. A click while
   * the bytes are on their way does nothing (M52); `force` starts anew all the same.
   */
  retryFile(force = false): void {
    if (this.doc.type !== "ready" || (this.#inFlight === this.#token && !force)) return;
    void this.loadFile(this.doc.details, ++this.#token);
  }

  /** Releases the open source, when the view goes. */
  dispose(): void {
    this.#token++;
    this.setFile({ type: "none" });
  }

  private async load(id: DocumentId): Promise<void> {
    const token = ++this.#token;
    if (id !== this.id) this.setFile({ type: "none" });
    this.id = id;
    this.doc = { type: "loading" };
    let details: DocumentDetails | null;
    try {
      details = await backend.api.get_document({ id });
    } catch (error) {
      if (token !== this.#token) return;
      this.doc = isCancelled(error)
        ? { type: "idle" }
        : { type: "failed", error: asApiError(error) };
      return;
    }
    if (token !== this.#token) return;
    if (details === null) {
      this.doc = { type: "removed" };
      this.setFile({ type: "none" });
      return;
    }
    this.doc = { type: "ready", details };
    await this.loadFile(details, token);
  }

  private async loadFile(details: DocumentDetails, token: number): Promise<void> {
    const { record, content } = details;
    const kind = record.format === "pdf" || record.format === "image" ? record.format : null;
    // Text formats show the content; without content there is nothing to mark (F-M9).
    if (kind === null || content === null) return this.setFile({ type: "none" });
    if (tooLarge(kind, record.size_bytes)) {
      return this.setFile({
        type: "tooLarge",
        size: Math.round((record.size_bytes ?? 0) / 1_000_000),
      });
    }
    if (this.file.type !== "ready") this.setFile({ type: "loading" });
    let file;
    this.#inFlight = token;
    try {
      file = await backend.api.document_file({ id: record.id });
    } catch (error) {
      if (token !== this.#token) return;
      this.#inFlight = null;
      const failure = asApiError(error);
      if (failure.kind === "io") this.setFile({ type: "unreachable", error: failure });
      else if (failure.kind === "not_found") this.setFile({ type: "notFound", error: failure });
      else this.setFile({ type: "failed", error: failure });
      return;
    }
    if (token !== this.#token) return;
    let source: PageSource;
    try {
      source = await openSource(kind, file.bytes, content.pages);
    } catch (error) {
      if (token !== this.#token) return;
      this.#inFlight = null;
      const detail = error instanceof Error ? error.message : String(error);
      const unknownImage = error instanceof Error && error.name === "UnknownImageError";
      this.setFile({
        type: "unrenderable",
        reason: unknownImage ? "format" : "file",
        detail: error instanceof UnsupportedError ? `unsupported: ${detail}` : detail,
      });
      return;
    }
    if (token !== this.#token) {
      source.release();
      return;
    }
    this.#inFlight = null;
    this.setFile({ type: "ready", source, changed: file.changed });
  }

  private setFile(next: FileState): void {
    const previous = this.file;
    if (previous.type === "ready" && (next.type !== "ready" || next.source !== previous.source)) {
      previous.source.release();
    }
    this.file = next;
  }
}
