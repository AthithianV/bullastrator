<script lang="ts">
    import * as Dialog from "ui/dialog";

    import {
        Check,
        ChevronDown,
        ChevronRight,
        ChevronsDownUp,
        ChevronsUpDown,
        Copy,
        LoaderCircle,
        Share,
    } from "@lucide/svelte";
    import {
        createVirtualizer,
        type SvelteVirtualizer,
    } from "@tanstack/svelte-virtual";
    import { untrack } from "svelte";
    import { get, type Readable } from "svelte/store";
    import InfiniteScanLoader from "shared/components/loaders/InfiniteScanLoader.svelte";
    import {
        EXPORT_JOB_DATA_PAGE_SIZE,
        useGetJobData,
    } from "../hooks/job.hooks.svelte";
    import { cn } from "utils";
    import { useQueueState } from "$lib/features/queue/store/queueContext.svelte";
    import Badge from "$lib/shared/components/ui/badge/badge.svelte";
    import { Button } from "shared/components/ui/button";
    import { Checkbox } from "ui/checkbox";
    import { Label } from "ui/label";
    import TooltipContent from "shared/components/ui/tooltip/tooltip-content.svelte";
    import TooltipTrigger from "shared/components/ui/tooltip/tooltip-trigger.svelte";
    import Tooltip from "shared/components/ui/tooltip/tooltip.svelte";
    import { globalStore } from "shared/stores/global.svelte";

    let open = $state(false);
    let includeFailedReason = $state(false);
    let collapsedAll = $state(false);
    let toggledIndices = $state<Set<number>>(new Set());
    let copiedAll = $state(false);
    let copiedRowIndex = $state<number | null>(null);

    const queueState = useQueueState();
    const jobDataQuery = useGetJobData(
        () => open,
        () => includeFailedReason,
    );

    const selectedCount = $derived(queueState.active.selectedJobIds.length);
    const isSelectionMode = $derived(selectedCount > 0);
    const totalJobs = $derived(
        isSelectionMode
            ? selectedCount
            : (queueState.jobCounts[queueState.currentStatus] ?? 0),
    );
    const loadedJobs = $derived(
        jobDataQuery.data?.pages.flatMap((page) => page) ?? [],
    );
    const loadedCount = $derived(loadedJobs.length);
    const isFetching = $derived(
        jobDataQuery.isFetching || jobDataQuery.isFetchingNextPage,
    );
    const remainingCount = $derived(
        totalJobs > 0 ? Math.max(totalJobs - loadedCount, 0) : 0,
    );
    const nextBatchSize = $derived(
        remainingCount > 0
            ? Math.min(EXPORT_JOB_DATA_PAGE_SIZE, remainingCount)
            : EXPORT_JOB_DATA_PAGE_SIZE,
    );

    let parentRef: HTMLDivElement | null = $state(null);
    let rowVirtualizer = $state<Readable<
        SvelteVirtualizer<HTMLDivElement, Element>
    > | null>(null);

    $effect(() => {
        if (!parentRef) {
            rowVirtualizer = null;
            return;
        }

        if (!rowVirtualizer) {
            rowVirtualizer = createVirtualizer({
                count: untrack(() => loadedJobs.length),
                getScrollElement: () => parentRef,
                estimateSize: () => 140,
                overscan: 6,
            });
        }

        const ro = new ResizeObserver(() => {
            if (rowVirtualizer) {
                get(rowVirtualizer).measure();
            }
        });

        ro.observe(parentRef);
        return () => ro.disconnect();
    });

    $effect(() => {
        const count = loadedJobs.length;
        if (rowVirtualizer && parentRef) {
            const instance = get(rowVirtualizer);
            untrack(() => {
                instance.setOptions({
                    count,
                    getScrollElement: () => parentRef!,
                    estimateSize: () => 140,
                    overscan: 6,
                });
                instance.measure();
            });
        }
    });

    function measureItem(node: HTMLElement, _key: string) {
        const measure = () => {
            if (rowVirtualizer) {
                get(rowVirtualizer).measureElement(node);
            }
        };
        queueMicrotask(measure);
        return {
            update(_nextKey: string) {
                queueMicrotask(measure);
            },
        };
    }

    function isRowCollapsed(index: number) {
        return collapsedAll
            ? !toggledIndices.has(index)
            : toggledIndices.has(index);
    }

    function toggleRow(index: number) {
        const next = new Set(toggledIndices);
        if (next.has(index)) {
            next.delete(index);
        } else {
            next.add(index);
        }
        toggledIndices = next;
    }

    function setAllCollapsed(collapsed: boolean) {
        collapsedAll = collapsed;
        toggledIndices = new Set();
    }

    function formatJob(job: unknown) {
        return JSON.stringify(job, null, 2);
    }

    function getJobPreview(job: unknown) {
        const raw = JSON.stringify(job);
        if (!raw) return "null";
        return raw.length > 140 ? `${raw.slice(0, 140)}...` : raw;
    }

    async function copyAll() {
        if (loadedJobs.length === 0) return;
        try {
            await navigator.clipboard.writeText(
                JSON.stringify(loadedJobs, null, 2),
            );
            copiedAll = true;
            setTimeout(() => {
                copiedAll = false;
            }, 1200);
        } catch (err) {
            console.error("Failed to copy: ", err);
        }
    }

    async function copyRow(index: number, job: unknown) {
        try {
            await navigator.clipboard.writeText(formatJob(job));
            copiedRowIndex = index;
            setTimeout(() => {
                if (copiedRowIndex === index) copiedRowIndex = null;
            }, 1000);
        } catch (err) {
            console.error("Failed to copy: ", err);
        }
    }
</script>

<Dialog.Root bind:open>
    <Tooltip>
        <TooltipTrigger>
            {#snippet child({ props })}
                <Dialog.Trigger
                    {...props}
                    data-queue-shortcut="export"
                    class={cn(
                        "py-2 px-3! cursor-pointer rounded-sm border",
                        "shadow",
                        " hover:bg-card hover:text-primary",
                    )}
                >
                    <Share class="h-4 w-4" />
                </Dialog.Trigger>
            {/snippet}
        </TooltipTrigger>
        <TooltipContent>
            Export
            <kbd
                class="ml-2 rounded border border-border/50 px-1.5 py-0.5 font-mono text-[10px]"
            >
                {globalStore.shortcut("E")}
            </kbd>
        </TooltipContent>
    </Tooltip>
    <Dialog.Content
        class="bg-card! w-[50vw] max-w-[50vw] sm:max-w-[50vw] border-none p-3 gap-2"
    >
        <div
            class="flex flex-wrap items-center justify-between gap-2 px-3 pt-2 pb-1 pr-9"
        >
            <h3 class="font-semibold text-lg flex items-center gap-2">
                <span>Job Data - ({queueState.queueName})</span>
                <Badge>{queueState.active.status}</Badge>
            </h3>
        </div>

        <div class="relative rounded-sm bg-muted/10 shadow min-w-0">
            <InfiniteScanLoader loading={isFetching} />

            <div class="flex items-center gap-1 p-1 border-b border-border/40">
                <Button
                    size="icon"
                    variant="ghost"
                    class="size-7"
                    onclick={copyAll}
                    disabled={loadedCount === 0}
                    title="Copy All JSON"
                >
                    {#if copiedAll}
                        <Check class="text-green-500" size={14} />
                    {:else}
                        <Copy size={14} />
                    {/if}
                </Button>

                <Button
                    size="icon"
                    variant="ghost"
                    class="size-7"
                    onclick={() => setAllCollapsed(true)}
                    disabled={loadedCount === 0}
                    title="Collapse All"
                >
                    <ChevronsDownUp size={14} />
                </Button>

                <Button
                    size="icon"
                    variant="ghost"
                    class="size-7"
                    onclick={() => setAllCollapsed(false)}
                    disabled={loadedCount === 0}
                    title="Expand All"
                >
                    <ChevronsUpDown size={14} />
                </Button>
            </div>

            <div
                bind:this={parentRef}
                class="h-[60vh] overflow-y-auto bg-black rounded-b-sm p-2 font-mono text-xs min-w-0"
            >
                {#if loadedCount === 0}
                    <div class="p-3 text-muted-foreground">
                        {isFetching ? "Loading jobs..." : "[]"}
                    </div>
                {:else if $rowVirtualizer}
                    <div
                        class="relative w-full"
                        style="height: {$rowVirtualizer.getTotalSize()}px;"
                    >
                        {#each $rowVirtualizer.getVirtualItems() as virtualRow (virtualRow.key)}
                            {@const job = loadedJobs[virtualRow.index]}
                            {@const collapsed = isRowCollapsed(
                                virtualRow.index,
                            )}
                            <div
                                data-index={virtualRow.index}
                                use:measureItem={`${virtualRow.index}:${collapsed}:${includeFailedReason}:${jobDataQuery.dataUpdatedAt}`}
                                class="absolute top-0 left-0 w-full pb-2"
                                style="transform: translateY({virtualRow.start}px);"
                            >
                                <div
                                    class="rounded border border-border/30 bg-zinc-950/90 overflow-hidden"
                                >
                                    <div
                                        class="flex items-center justify-between gap-2 px-2 py-1 bg-zinc-900/70 border-b border-border/20"
                                    >
                                        <button
                                            type="button"
                                            class="flex items-center gap-1.5 min-w-0 flex-1 text-left cursor-pointer text-muted-foreground hover:text-foreground"
                                            onclick={() =>
                                                toggleRow(virtualRow.index)}
                                        >
                                            {#if collapsed}
                                                <ChevronRight
                                                    size={13}
                                                    class="shrink-0"
                                                />
                                            {:else}
                                                <ChevronDown
                                                    size={13}
                                                    class="shrink-0"
                                                />
                                            {/if}
                                            <span
                                                class="text-[11px] font-semibold shrink-0 text-primary/80"
                                            >
                                                #{virtualRow.index + 1}
                                            </span>
                                            {#if collapsed}
                                                <span
                                                    class="truncate text-[11px] text-muted-foreground/80"
                                                >
                                                    {getJobPreview(job)}
                                                </span>
                                            {/if}
                                        </button>

                                        <Button
                                            size="icon"
                                            variant="ghost"
                                            class="size-6 shrink-0"
                                            onclick={() =>
                                                copyRow(virtualRow.index, job)}
                                            title="Copy Job JSON"
                                        >
                                            {#if copiedRowIndex === virtualRow.index}
                                                <Check
                                                    class="text-green-500"
                                                    size={12}
                                                />
                                            {:else}
                                                <Copy size={12} />
                                            {/if}
                                        </Button>
                                    </div>

                                    {#if !collapsed}
                                        <pre
                                            class="px-3 py-2 text-[13px] leading-5 overflow-x-auto text-zinc-200">{formatJob(
                                                job,
                                            )}</pre>
                                    {/if}
                                </div>
                            </div>
                        {/each}
                    </div>
                {/if}
            </div>
        </div>

        <div
            class="flex flex-wrap items-center justify-between gap-2 px-3 pt-1"
        >
            <div class="text-xs text-muted-foreground">
                {#if jobDataQuery.isError}
                    <span class="text-destructive">
                        {jobDataQuery.error?.message ||
                            "Failed to fetch job data"}
                    </span>
                {:else if isFetching}
                    {jobDataQuery.isFetchingNextPage
                        ? "Fetching more jobs..."
                        : "Fetching jobs..."}
                {:else if !isSelectionMode && jobDataQuery.hasNextPage}
                    Showing first {loadedCount}{totalJobs > 0
                        ? ` of ${totalJobs}`
                        : ""} jobs. Load more to include additional jobs.
                {:else if loadedCount > 0}
                    All {loadedCount}
                    {isSelectionMode ? "selected " : ""}jobs loaded.
                {:else}
                    No job data available.
                {/if}
            </div>

            <div class="flex items-center gap-2">
                <div class="flex items-center gap-2">
                    <Checkbox
                        id="show-failed-reason"
                        bind:checked={includeFailedReason}
                    />
                    <Label
                        for="show-failed-reason"
                        class="text-xs font-normal text-muted-foreground cursor-pointer select-none"
                    >
                        Show Failed Reason
                    </Label>
                </div>
                {#if !isSelectionMode && jobDataQuery.hasNextPage}
                    <Button
                        size="sm"
                        variant="outline"
                        disabled={jobDataQuery.isFetchingNextPage}
                        onclick={() => jobDataQuery.fetchNextPage()}
                    >
                        {#if jobDataQuery.isFetchingNextPage}
                            <LoaderCircle
                                class="mr-1.5 h-3.5 w-3.5 animate-spin"
                            />
                            Loading...
                        {:else}
                            Load More (+{nextBatchSize})
                        {/if}
                    </Button>
                {/if}
            </div>
        </div>
    </Dialog.Content>
</Dialog.Root>
