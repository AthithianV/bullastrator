<script lang="ts">
    import * as Dialog from "ui/dialog";
    import {
        Activity,
        AlertTriangle,
        ChartColumn,
        Clock,
        Info,
        RefreshCcw,
        Timer,
    } from "@lucide/svelte";
    import InfiniteScanLoader from "shared/components/loaders/InfiniteScanLoader.svelte";
    import { Button } from "shared/components/ui/button";
    import Badge from "$lib/shared/components/ui/badge/badge.svelte";
    import Tooltip from "shared/components/ui/tooltip/tooltip.svelte";
    import TooltipTrigger from "shared/components/ui/tooltip/tooltip-trigger.svelte";
    import TooltipContent from "shared/components/ui/tooltip/tooltip-content.svelte";
    import { cn } from "tailwind-variants";
    import { useGetQueueMetrics } from "queue/hooks/queue.hooks";
    import type { JobTimingPoint, TimingStats } from "queue/interface/queue.types";
    import { useQueueState } from "queue/store/queueContext.svelte";

    const RANGE_OPTIONS = [
        { label: "15m", value: 15 },
        { label: "1h", value: 60 },
        { label: "6h", value: 360 },
        { label: "24h", value: 1440 },
    ] as const;

    let open = $state(false);
    let rangeMinutes = $state(60);
    let hoveredBar = $state<number | null>(null);
    let hoveredResponseIdx = $state<number | null>(null);
    let hoveredProcessIdx = $state<number | null>(null);

    const queueState = useQueueState();
    const metricsQuery = useGetQueueMetrics(
        () => open,
        () => rangeMinutes,
    );

    const metrics = $derived(metricsQuery.data);
    const completedData = $derived(metrics?.completed.data ?? []);
    const failedData = $derived(metrics?.failed.data ?? []);
    const bucketCount = $derived(
        Math.max(completedData.length, failedData.length),
    );
    const maxBucketTotal = $derived.by(() => {
        let max = 1;
        for (let i = 0; i < bucketCount; i++) {
            const total = (completedData[i] ?? 0) + (failedData[i] ?? 0);
            if (total > max) max = total;
        }
        return max;
    });

    const recentTimings = $derived(metrics?.recentTimings ?? []);
    const maxResponseMs = $derived(
        Math.max(1, ...recentTimings.map((p) => p.responseMs)),
    );
    const maxProcessMs = $derived(
        Math.max(1, ...recentTimings.map((p) => p.processMs)),
    );

    const activeRangeLabel = $derived(
        RANGE_OPTIONS.find((r) => r.value === rangeMinutes)?.label ??
            `${rangeMinutes}m`,
    );

    function formatMs(ms: number) {
        if (!Number.isFinite(ms) || ms <= 0) return "0 ms";
        if (ms < 1000) return `${Math.round(ms)} ms`;
        const secs = ms / 1000;
        if (secs < 60) return `${secs.toFixed(secs < 10 ? 2 : 1)} s`;
        const mins = Math.floor(secs / 60);
        const remSecs = Math.round(secs % 60);
        return remSecs > 0 ? `${mins}m ${remSecs}s` : `${mins}m`;
    }

    function formatRate(rate: number) {
        if (rate === 0) return "0";
        if (rate < 1) return rate.toFixed(2);
        if (rate < 100) return rate.toFixed(1);
        return Math.round(rate).toLocaleString();
    }

    function formatBucketTime(index: number) {
        const anchorTs =
            metrics?.completed.prevTs || metrics?.failed.prevTs || Date.now();
        const minutesAgo = Math.max(0, bucketCount - 1 - index);
        const date = new Date(anchorTs - minutesAgo * 60_000);
        return date.toLocaleTimeString([], {
            hour: "2-digit",
            minute: "2-digit",
        });
    }

    function formatTimestamp(ts: number) {
        return new Date(ts).toLocaleTimeString([], {
            hour: "2-digit",
            minute: "2-digit",
            second: "2-digit",
        });
    }

    function buildSeriesGeometry(
        points: JobTimingPoint[],
        key: "responseMs" | "processMs",
        maxVal: number,
        width = 360,
        height = 120,
    ) {
        const padX = 8;
        const padY = 12;
        const usableW = width - padX * 2;
        const usableH = height - padY * 2;
        if (points.length === 0) {
            return { line: "", area: "", coords: [] as { x: number; y: number; point: JobTimingPoint; value: number }[] };
        }
        const coords = points.map((point, idx) => {
            const value = point[key];
            const x =
                points.length === 1
                    ? width / 2
                    : padX + (idx / (points.length - 1)) * usableW;
            const y = padY + usableH - (value / maxVal) * usableH;
            return { x, y, point, value };
        });
        const line = coords
            .map((c, i) => `${i === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
            .join(" ");
        const baseY = padY + usableH;
        const area =
            coords.length === 1
                ? `M ${coords[0].x.toFixed(1)} ${baseY} L ${coords[0].x.toFixed(1)} ${coords[0].y.toFixed(1)} Z`
                : `${line} L ${coords[coords.length - 1].x.toFixed(1)} ${baseY} L ${coords[0].x.toFixed(1)} ${baseY} Z`;
        return { line, area, coords };
    }

    const responseGeom = $derived(
        buildSeriesGeometry(recentTimings, "responseMs", maxResponseMs),
    );
    const processGeom = $derived(
        buildSeriesGeometry(recentTimings, "processMs", maxProcessMs),
    );

    const completedSparkMax = $derived(maxBucketTotal);
</script>

{#snippet timingCard(
    title: string,
    subtitle: string,
    accent: "sky" | "violet",
    stats: TimingStats | undefined,
    geom: ReturnType<typeof buildSeriesGeometry>,
    maxVal: number,
    hoveredIdx: number | null,
    onHover: (idx: number | null) => void,
    gradientId: string,
)}
    {@const strokeColor = accent === "sky" ? "#38bdf8" : "#a78bfa"}
    {@const activePoint =
        hoveredIdx !== null && geom.coords[hoveredIdx]
            ? geom.coords[hoveredIdx]
            : null}
    <div
        class="rounded-lg border border-border/50 bg-background/70 p-3.5 flex flex-col gap-2.5"
    >
        <div class="flex items-start justify-between gap-2">
            <div>
                <h4 class="text-sm font-semibold text-foreground">{title}</h4>
                <p class="text-xs text-muted-foreground">{subtitle}</p>
            </div>
            {#if activePoint}
                <div class="text-right font-mono text-[11px] leading-tight">
                    <div class="font-semibold text-foreground">
                        {formatMs(activePoint.value)}
                    </div>
                    <div class="text-muted-foreground">
                        #{activePoint.point.id} · {formatTimestamp(
                            activePoint.point.finishedOn,
                        )}
                    </div>
                </div>
            {:else if stats && stats.sampleCount > 0}
                <Badge variant="outline" class="font-mono text-[11px]">
                    {stats.sampleCount} jobs
                </Badge>
            {/if}
        </div>

        {#if geom.coords.length === 0}
            <div
                class="h-[120px] flex items-center justify-center rounded border border-dashed border-border/50 text-xs text-muted-foreground"
            >
                No completed or failed jobs sampled yet.
            </div>
        {:else}
            <div class="relative">
                <svg
                    viewBox="0 0 360 120"
                    class="w-full h-[120px] overflow-visible"
                    role="img"
                    aria-label={title}
                >
                    <defs>
                        <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
                            <stop
                                offset="0%"
                                stop-color={strokeColor}
                                stop-opacity="0.32"
                            />
                            <stop
                                offset="100%"
                                stop-color={strokeColor}
                                stop-opacity="0.02"
                            />
                        </linearGradient>
                    </defs>

                    {#each [0, 0.5, 1] as step}
                        {@const y = 12 + 96 * step}
                        <line
                            x1="8"
                            y1={y}
                            x2="352"
                            y2={y}
                            stroke="currentColor"
                            class="text-border/40"
                            stroke-dasharray="3 3"
                            stroke-width="1"
                        />
                    {/each}

                    <path d={geom.area} fill={`url(#${gradientId})`} />
                    <path
                        d={geom.line}
                        fill="none"
                        stroke={strokeColor}
                        stroke-width="2"
                        stroke-linejoin="round"
                        stroke-linecap="round"
                    />

                    {#if activePoint}
                        <line
                            x1={activePoint.x}
                            y1="12"
                            x2={activePoint.x}
                            y2="108"
                            stroke={strokeColor}
                            stroke-opacity="0.4"
                            stroke-dasharray="2 2"
                        />
                    {/if}

                    {#each geom.coords as c, i}
                        <!-- svelte-ignore a11y_no_static_element_interactions -->
                        <circle
                            cx={c.x}
                            cy={c.y}
                            r={hoveredIdx === i ? 4.5 : 2.5}
                            fill={c.point.status === "failed"
                                ? "#f43f5e"
                                : strokeColor}
                            class="transition-all cursor-crosshair"
                            onmouseenter={() => onHover(i)}
                            onmouseleave={() => onHover(null)}
                        />
                    {/each}
                </svg>
                <div
                    class="flex justify-between text-[10px] font-mono text-muted-foreground/70 -mt-1"
                >
                    <span>Max {formatMs(maxVal)}</span>
                    <span>Oldest → Newest</span>
                </div>
            </div>
        {/if}

        <div
            class="grid grid-cols-4 gap-2 pt-2 border-t border-border/40 text-center"
        >
            <div>
                <div class="text-[10px] uppercase tracking-wider text-muted-foreground">
                    Min
                </div>
                <div class="font-mono text-xs font-medium text-foreground">
                    {formatMs(stats?.minMs ?? 0)}
                </div>
            </div>
            <div>
                <div class="text-[10px] uppercase tracking-wider text-muted-foreground">
                    P50
                </div>
                <div class="font-mono text-xs font-medium text-foreground">
                    {formatMs(stats?.p50Ms ?? 0)}
                </div>
            </div>
            <div>
                <div class="text-[10px] uppercase tracking-wider text-muted-foreground">
                    P95
                </div>
                <div class="font-mono text-xs font-medium text-foreground">
                    {formatMs(stats?.p95Ms ?? 0)}
                </div>
            </div>
            <div>
                <div class="text-[10px] uppercase tracking-wider text-muted-foreground">
                    Max
                </div>
                <div class="font-mono text-xs font-medium text-foreground">
                    {formatMs(stats?.maxMs ?? 0)}
                </div>
            </div>
        </div>
    </div>
{/snippet}

<Dialog.Root bind:open>
    <Tooltip>
        <TooltipTrigger>
            {#snippet child({ props })}
                <Dialog.Trigger
                    {...props}
                    class={cn(
                        "inline-flex items-center justify-center py-2 px-3! cursor-pointer rounded-sm text-sm font-medium",
                        "bg-accent hover:text-primary shadow border hover:bg-card!",
                    )}
                    aria-label="Queue Metrics"
                >
                    <ChartColumn class="h-4 w-4" />
                </Dialog.Trigger>
            {/snippet}
        </TooltipTrigger>
        <TooltipContent>Queue Metrics</TooltipContent>
    </Tooltip>

    <Dialog.Content
        class="bg-card! w-[68vw] max-w-[960px] sm:max-w-[960px] max-h-[88vh] overflow-y-auto border-none p-4 gap-3"
    >
        <div
            class="flex flex-wrap items-center justify-between gap-2 pr-8"
        >
            <h3 class="font-semibold text-lg flex items-center gap-2">
                <span>Metrics - ({queueState.queueName})</span>
                <Badge variant="secondary" class="font-mono">
                    {activeRangeLabel}
                </Badge>
            </h3>

            <div class="flex items-center gap-2">
                <div
                    class="inline-flex items-center rounded-md border border-border/60 bg-background p-0.5"
                >
                    {#each RANGE_OPTIONS as option}
                        <button
                            type="button"
                            class={cn(
                                "px-2.5 py-1 text-xs font-mono rounded-sm cursor-pointer transition-colors",
                                rangeMinutes === option.value
                                    ? "bg-primary text-primary-foreground font-semibold"
                                    : "text-muted-foreground hover:text-foreground",
                            )}
                            onclick={() => (rangeMinutes = option.value)}
                        >
                            {option.label}
                        </button>
                    {/each}
                </div>

                <Button
                    size="sm"
                    variant="outline"
                    class="h-7 px-2.5 text-xs"
                    disabled={metricsQuery.isFetching}
                    onclick={() => void metricsQuery.refetch()}
                >
                    <RefreshCcw
                        class={cn(
                            "h-3.5 w-3.5",
                            metricsQuery.isFetching && "animate-spin",
                        )}
                    />
                    Refresh
                </Button>
            </div>
        </div>

        <div class="relative flex flex-col gap-3">
            <InfiniteScanLoader loading={metricsQuery.isFetching} />

            {#if metricsQuery.isError}
                <div
                    class="rounded-md border border-destructive/40 bg-destructive/10 p-4 text-sm text-destructive"
                >
                    {metricsQuery.error?.message || "Failed to load queue metrics"}
                </div>
            {:else}
                <!-- KPI Summary Row -->
                <div class="grid grid-cols-2 md:grid-cols-4 gap-2.5">
                    <div
                        class="rounded-lg border border-border/50 bg-background/70 p-3.5"
                    >
                        <div class="flex items-center justify-between text-xs text-muted-foreground">
                            <span>Throughput</span>
                            <Activity class="h-3.5 w-3.5 text-emerald-500" />
                        </div>
                        <div class="mt-1.5 font-mono text-xl font-bold text-foreground">
                            {formatRate(metrics?.completed.avgPerMin ?? 0)}
                            <span class="text-xs font-normal text-muted-foreground">
                                /min
                            </span>
                        </div>
                        <div class="mt-0.5 text-[11px] font-mono text-muted-foreground">
                            {(metrics?.completed.windowTotal ?? 0).toLocaleString()} done · peak {metrics?.completed.peakPerMin ?? 0}/m
                        </div>
                    </div>

                    <div
                        class="rounded-lg border border-border/50 bg-background/70 p-3.5"
                    >
                        <div class="flex items-center justify-between text-xs text-muted-foreground">
                            <span>Error Rate</span>
                            <AlertTriangle
                                class={cn(
                                    "h-3.5 w-3.5",
                                    (metrics?.errorRatePct ?? 0) > 0
                                        ? "text-rose-500"
                                        : "text-muted-foreground",
                                )}
                            />
                        </div>
                        <div
                            class={cn(
                                "mt-1.5 font-mono text-xl font-bold",
                                (metrics?.errorRatePct ?? 0) > 0
                                    ? "text-rose-500"
                                    : "text-foreground",
                            )}
                        >
                            {(metrics?.errorRatePct ?? 0).toFixed(1)}%
                        </div>
                        <div class="mt-0.5 text-[11px] font-mono text-muted-foreground">
                            {(metrics?.failed.windowTotal ?? 0).toLocaleString()} failed in {activeRangeLabel}
                        </div>
                    </div>

                    <div
                        class="rounded-lg border border-border/50 bg-background/70 p-3.5"
                    >
                        <div class="flex items-center justify-between text-xs text-muted-foreground">
                            <span>Response Time</span>
                            <Clock class="h-3.5 w-3.5 text-sky-400" />
                        </div>
                        <div class="mt-1.5 font-mono text-xl font-bold text-foreground">
                            {formatMs(metrics?.responseTime.avgMs ?? 0)}
                        </div>
                        <div class="mt-0.5 text-[11px] font-mono text-muted-foreground">
                            Wait · P95 {formatMs(metrics?.responseTime.p95Ms ?? 0)}
                        </div>
                    </div>

                    <div
                        class="rounded-lg border border-border/50 bg-background/70 p-3.5"
                    >
                        <div class="flex items-center justify-between text-xs text-muted-foreground">
                            <span>Process Time</span>
                            <Timer class="h-3.5 w-3.5 text-violet-400" />
                        </div>
                        <div class="mt-1.5 font-mono text-xl font-bold text-foreground">
                            {formatMs(metrics?.processTime.avgMs ?? 0)}
                        </div>
                        <div class="mt-0.5 text-[11px] font-mono text-muted-foreground">
                            Exec · P95 {formatMs(metrics?.processTime.p95Ms ?? 0)}
                        </div>
                    </div>
                </div>

                <!-- Throughput Chart -->
                <div
                    class="rounded-lg border border-border/50 bg-background/70 p-3.5 flex flex-col gap-2.5"
                >
                    <div class="flex flex-wrap items-center justify-between gap-2">
                        <div>
                            <h4 class="text-sm font-semibold text-foreground">
                                Throughput ({activeRangeLabel})
                            </h4>
                            <p class="text-xs text-muted-foreground">
                                Completed vs failed jobs per minute from BullMQ metrics
                            </p>
                        </div>

                        <div class="flex items-center gap-3 text-xs">
                            {#if hoveredBar !== null && bucketCount > 0}
                                <span class="font-mono text-foreground">
                                    {formatBucketTime(hoveredBar)} ·
                                    <span class="text-emerald-500">
                                        {completedData[hoveredBar] ?? 0} done
                                    </span>
                                    ·
                                    <span class="text-rose-500">
                                        {failedData[hoveredBar] ?? 0} failed
                                    </span>
                                </span>
                            {:else}
                                <span class="inline-flex items-center gap-1.5 text-muted-foreground">
                                    <span class="h-2 w-2 rounded-full bg-emerald-500"></span>
                                    Completed
                                </span>
                                <span class="inline-flex items-center gap-1.5 text-muted-foreground">
                                    <span class="h-2 w-2 rounded-full bg-rose-500"></span>
                                    Failed
                                </span>
                            {/if}
                        </div>
                    </div>

                    {#if metrics && !metrics.metricsEnabled}
                        <div
                            class="flex items-start gap-2.5 rounded-md border border-dashed border-border/60 bg-muted/30 p-3.5 text-xs text-muted-foreground"
                        >
                            <Info class="h-4 w-4 shrink-0 mt-0.5 text-sky-400" />
                            <div class="space-y-1">
                                <p class="font-medium text-foreground">
                                    Throughput metrics are not enabled on this queue's workers yet.
                                </p>
                                <p>
                                    Enable BullMQ metrics on your worker with
                                    <code
                                        class="rounded bg-background px-1.5 py-0.5 font-mono text-[11px] text-foreground"
                                    >
                                        {"metrics: { maxDataPoints: MetricsTime.TWO_WEEKS }"}
                                    </code>
                                    to record per-minute completed and failed counts.
                                </p>
                            </div>
                        </div>
                    {:else if bucketCount === 0}
                        <div
                            class="h-[140px] flex items-center justify-center rounded border border-dashed border-border/50 text-xs text-muted-foreground"
                        >
                            {metricsQuery.isLoading
                                ? "Loading throughput metrics..."
                                : "No metric data points recorded in this window."}
                        </div>
                    {:else}
                        <div class="relative h-[140px] flex items-end gap-[2px] pt-4 pb-1 px-1">
                            {#each Array.from({ length: bucketCount }, (_, i) => i) as i}
                                {@const done = completedData[i] ?? 0}
                                {@const fail = failedData[i] ?? 0}
                                {@const total = done + fail}
                                {@const heightPct = (total / completedSparkMax) * 100}
                                {@const failShare = total > 0 ? (fail / total) * 100 : 0}
                                {@const doneShare = total > 0 ? (done / total) * 100 : 0}
                                <!-- svelte-ignore a11y_no_static_element_interactions -->
                                <div
                                    class="flex-1 h-full flex flex-col justify-end group cursor-crosshair min-w-[2px]"
                                    onmouseenter={() => (hoveredBar = i)}
                                    onmouseleave={() => (hoveredBar = null)}
                                >
                                    {#if total > 0}
                                        <div
                                            class={cn(
                                                "w-full flex flex-col overflow-hidden rounded-t-[2px] transition-opacity",
                                                hoveredBar !== null &&
                                                    hoveredBar !== i &&
                                                    "opacity-45",
                                            )}
                                            style="height: {Math.max(heightPct, 3)}%;"
                                        >
                                            {#if fail > 0}
                                                <div
                                                    class="w-full bg-rose-500"
                                                    style="height: {failShare}%;"
                                                ></div>
                                            {/if}
                                            {#if done > 0}
                                                <div
                                                    class="w-full bg-emerald-500"
                                                    style="height: {doneShare}%;"
                                                ></div>
                                            {/if}
                                        </div>
                                    {:else}
                                        <div
                                            class="w-full h-[2px] rounded bg-border/40 group-hover:bg-muted-foreground/50"
                                        ></div>
                                    {/if}
                                </div>
                            {/each}
                        </div>
                        <div
                            class="flex justify-between text-[10px] font-mono text-muted-foreground/70"
                        >
                            <span>{formatBucketTime(0)}</span>
                            <span>Peak: {completedSparkMax.toLocaleString()} jobs/min</span>
                            <span>{formatBucketTime(bucketCount - 1)}</span>
                        </div>
                    {/if}
                </div>

                <!-- Response Time & Process Time Charts -->
                <div class="grid grid-cols-1 md:grid-cols-2 gap-2.5">
                    {@render timingCard(
                        "Response Time",
                        "Wait time from enqueue until worker pickup (recent 100 jobs)",
                        "sky",
                        metrics?.responseTime,
                        responseGeom,
                        maxResponseMs,
                        hoveredResponseIdx,
                        (idx) => (hoveredResponseIdx = idx),
                        `response-grad-${queueState.tabId}`,
                    )}

                    {@render timingCard(
                        "Process Time",
                        "Execution time from pickup until finish (recent 100 jobs)",
                        "violet",
                        metrics?.processTime,
                        processGeom,
                        maxProcessMs,
                        hoveredProcessIdx,
                        (idx) => (hoveredProcessIdx = idx),
                        `process-grad-${queueState.tabId}`,
                    )}
                </div>
            {/if}
        </div>

        <div
            class="flex flex-wrap items-center justify-between gap-2 px-1 pt-1 text-xs text-muted-foreground"
        >
            <span>Auto-refreshes every 10s while open.</span>
            {#if metrics}
                <span class="font-mono">
                    All-time recorded: {metrics.completed.totalCount.toLocaleString()} done · {metrics.failed.totalCount.toLocaleString()} failed
                </span>
            {/if}
        </div>
    </Dialog.Content>
</Dialog.Root>
