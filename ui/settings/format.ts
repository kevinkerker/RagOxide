// Numbers as the status bar and the chat show them (definition "Größen und Zahlen"):
// download sizes and free space in GB with one decimal (bytes / 10^9) in the language of
// the interface, memory in whole GB (bytes / 1024^3), percent rounded down.
import { i18n, t } from "$shell";

/** Gigabytes with one decimal in the interface language (`4,5` or `4.5`). */
export function gigabytes(bytes: number): string {
  return new Intl.NumberFormat(i18n.language, {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  }).format(Math.max(0, bytes) / 1e9);
}

/** Memory of the machine in whole gigabytes, as the operating system counts it. */
export function memoryGigabytes(bytes: number): number {
  return Math.round(Math.max(0, bytes) / 1024 ** 3);
}

/** Percent of a fraction from 0 to 1, rounded down like the status bar. */
export function percent(fraction: number): number {
  return Math.floor(Math.min(1, Math.max(0, fraction)) * 100);
}

/**
 * A download size as text: "4,5 GB", "mindestens 4,5 GB" when files of unknown size
 * belong to it ("noch nicht bekannt" if that would read as 0,0), "unter 0,1 GB" for a
 * small known size.
 */
export function sizeText(bytes: number, unknownSizes = 0): string {
  if (unknownSizes > 0) {
    // Only files of unknown size, or a known part that would read as 0,0: say so.
    if (bytes < 50_000_000) return t("settings.sizeUnknown");
    return t("settings.atLeastGigabytes", { size: gigabytes(bytes) });
  }
  if (bytes > 0 && bytes < 50_000_000) {
    return t("settings.belowTenth", { size: gigabytes(100_000_000) });
  }
  return t("settings.gigabytes", { size: gigabytes(bytes) });
}
