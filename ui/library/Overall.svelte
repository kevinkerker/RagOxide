<!-- The line over the library while a synchronisation runs (ADR 0328): files done of all,
     the share of the work done (by size, within a file by pages, chunks for embedding) and
     the time left from the smoothed throughput; „wird berechnet“ while there are too few
     data, the reason while a file waits for the pause of ADR 0326/0327. Not announced to
     screen readers at every step (ADR 0052); the bar carries the value. -->
<script lang="ts">
  import { i18n, roundRemaining, t, type OverallProgress } from "$shell";

  interface Props {
    /** Files done and in all over the running synchronisations. */
    files: { completed: number; total: number };
    overall: OverallProgress;
  }

  let { files, overall }: Props = $props();

  const number = $derived(new Intl.NumberFormat(i18n.language));

  const time = $derived.by(() => {
    if (overall.waiting !== null) return t(`library.overall.waiting.${overall.waiting}`);
    if (overall.remainingSeconds === null) return t("library.overall.estimating");
    const left = roundRemaining(overall.remainingSeconds);
    switch (left.kind) {
      case "underMinute":
        return t("library.overall.remaining.underMinute");
      case "minutes":
        return t("library.overall.remaining.minutes", { minutes: left.minutes });
      case "hoursMinutes":
        return t("library.overall.remaining.hoursMinutes", {
          hours: left.hours,
          minutes: left.minutes,
        });
      case "hours":
        return t("library.overall.remaining.hours", { hours: number.format(left.hours) });
    }
  });

  const text = $derived(
    [
      t("library.overall.files", {
        count: files.total,
        completed: number.format(files.completed),
        total: number.format(files.total),
      }),
      overall.percent === null ? null : t("library.overall.percent", { percent: overall.percent }),
      time,
    ]
      .filter((part) => part !== null)
      .join(" · "),
  );
</script>

<div class="overall" data-waiting={overall.waiting ?? undefined}>
  <p>{text}</p>
  <div
    class="bar"
    role="progressbar"
    aria-label={t("library.overall.label")}
    aria-valuemin="0"
    aria-valuemax="100"
    aria-valuenow={overall.percent ?? undefined}
    aria-valuetext={text}
  >
    <span style:width="{overall.percent ?? 0}%"></span>
  </div>
</div>

<style>
  .overall {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    max-width: var(--page-max);
    margin-bottom: var(--space-4);
    color: var(--color-text-muted);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .bar {
    height: var(--progress-height);
    border-radius: var(--radius-mark);
    background: var(--color-track);
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--color-accent-text);
  }

  [data-waiting] .bar span {
    background: var(--color-text-muted);
  }
</style>
