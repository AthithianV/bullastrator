<script lang="ts">
    import * as Resizable from "ui/resizable";
    import {
        History,
        LoaderCircle,
        RefreshCcw,
        Search,
        Trash2,
        X,
    } from "@lucide/svelte";
    import DataEditor from "components/editor/Editor.svelte";
    import InfiniteScanLoader from "shared/components/loaders/InfiniteScanLoader.svelte";
    import Badge from "$lib/shared/components/ui/badge/badge.svelte";
    import { Button } from "shared/components/ui/button";
    import { Input } from "shared/components/ui/input";
    import Separator from "ui/separator/separator.svelte";
    import Tooltip from "ui/tooltip/tooltip.svelte";
    import TooltipTrigger from "ui/tooltip/tooltip-trigger.svelte";
    import TooltipContent from "ui/tooltip/tooltip-content.svelte";
    import {
        createVirtualizer,
        type SvelteVirtualizer,
    } from "@tanstack/svelte-virtual";
    import { untrack } from "svelte";
    import { get, type Readable } from "svelte/store";
    import { cn } from "tailwind-variants";
    import { timeAgo } from "helpers/date";
    import { useDebounce } from "shared/hooks/useDebounce.svelte";
    import { runtime } from "shared/runtime";
    import { useGetAllQueues } from "queue/hooks/queue.hooks";
    import { useClearAuditLogs, useGetAuditLogs } from "../hooks/audit.hooks";
    import { useGetActiveWorkspace } from "workspace/hooks/workspace.hooks";
    import type { AuditLogQuery } from "../interface/audit.types";

    const RESOURCE_OPTIONS = [
        { label: "All Resources", value: "" },
        { label: "Jobs", value: "job" },
        { label: "Queues", value: "queue" },
        { label: "Connections", value: "connection" },
        { label: "Folders", value: "folder" },
        { label: "Workspaces", value: "workspace" },
        { label: "Users", value: "user" },
    ] as const;

    let search = $state("");
    let queueFilter = $state("");
    let resourceType = $state("");
    let connectionId = $state("");
    let selectedEntryId = $state<string | null>(null);
    let detailViewSize = $state(0);
    let isHandlerActive = $state(false);

    const debouncedSearch = useDebounce(() => search.trim(), 300);
    const debouncedQueue = useDebounce(() => queueFilter.trim(), 300);
    const debouncedResource = useDebounce(() => resourceType, 300);

    const activeWorkspace = useGetActiveWorkspace();
    const connectionsQuery = useGetAllQueues();
    const { mutateAsync: clearLogs, isPending: isClearing } =
        useClearAuditLogs();

    const connections = $derived(connectionsQuery.data ?? []);

    const queryParams = $derived<AuditLogQuery>({
        workspaceId: activeWorkspace.data?.id || undefined,
        connectionId: connectionId || undefined,
        search: debouncedSearch() || undefined,
        queueName: debouncedQueue() || undefined,
        resourceType: debouncedResource() || undefined,
    });

    const logsQuery = useGetAuditLogs(() => queryParams);

    const items = $derived(
        logsQuery.data?.pages.flatMap((page) => page.items) ?? [],
    );
    const totalCount = $derived(logsQuery.data?.pages[0]?.total ?? 0);
    const isFetching = $derived(
        logsQuery.isFetching || logsQuery.isFetchingNextPage,
    );
    const selectedEntry = $derived(
        selectedEntryId
            ? (items.find((entry) => entry.id === selectedEntryId) ?? null)
            : null,
    );

    const hasActiveFilters = $derived(
        Boolean(
            search.trim() || queueFilter.trim() || resourceType || connectionId,
        ),
    );

    const gridClass = runtime.isWeb
        ? "grid grid-cols-[200px_300px_300px_350px_1fr] items-center"
        : "grid grid-cols-[200px_300px_350px_1fr] items-center";

    let scrollRef = $state<HTMLDivElement | null>(null);
    let rowVirtualizer = $state<Readable<
        SvelteVirtualizer<HTMLDivElement, Element>
    > | null>(null);

    const virtualCount = $derived(
        logsQuery.hasNextPage ? items.length + 1 : items.length,
    );

    // Create virtualizer & observe container resize
    $effect(() => {
        if (!scrollRef) {
            rowVirtualizer = null;
            return;
        }

        if (!rowVirtualizer) {
            rowVirtualizer = createVirtualizer({
                count: untrack(() => virtualCount),
                getScrollElement: () => scrollRef,
                estimateSize: () => 46,
                overscan: 10,
            });
        }

        const ro = new ResizeObserver(() => {
            if (rowVirtualizer) {
                get(rowVirtualizer).measure();
            }
        });

        ro.observe(scrollRef);
        return () => ro.disconnect();
    });

    // Keep virtualizer count synced with loaded items
    $effect(() => {
        const count = virtualCount;
        if (rowVirtualizer && scrollRef) {
            const instance = get(rowVirtualizer);
            untrack(() => {
                instance.setOptions({
                    count,
                    getScrollElement: () => scrollRef!,
                    estimateSize: () => 46,
                    overscan: 10,
                });
                instance.measure();
            });
        }
    });

    // Reset scroll position when filters change
    $effect(() => {
        void queryParams;
        if (scrollRef) {
            scrollRef.scrollTop = 0;
        }
    });

    // Automatic infinite scroll when near the bottom
    $effect(() => {
        if (
            !$rowVirtualizer ||
            !logsQuery.hasNextPage ||
            logsQuery.isFetchingNextPage
        ) {
            return;
        }

        const virtualItems = $rowVirtualizer.getVirtualItems();
        const lastItem = virtualItems[virtualItems.length - 1];
        if (!lastItem) return;

        if (lastItem.index >= items.length - 5) {
            void logsQuery.fetchNextPage();
        }
    });

    function resetFilters() {
        search = "";
        queueFilter = "";
        resourceType = "";
        connectionId = "";
    }

    function openEntry(entryId: string) {
        selectedEntryId = entryId;
        if (detailViewSize <= 0) {
            detailViewSize = 35;
        }
    }

    function closePanel() {
        selectedEntryId = null;
        detailViewSize = 0;
    }

    function actionBadgeClass(action: string) {
        if (action.includes("delete")) {
            return "border-rose-500/40 bg-rose-500/10 text-rose-500";
        }
        if (action.includes("retry") || action.includes("promote")) {
            return "border-amber-500/40 bg-amber-500/10 text-amber-500";
        }
        if (action.includes("pause")) {
            return "border-orange-500/40 bg-orange-500/10 text-orange-500";
        }
        if (
            action.includes("create") ||
            action.includes("add") ||
            action.includes("register")
        ) {
            return "border-emerald-500/40 bg-emerald-500/10 text-emerald-500";
        }
        return "border-sky-500/40 bg-sky-500/10 text-sky-400";
    }

    function formatMetadata(raw: string | null) {
        if (!raw) return "{}";
        try {
            return JSON.stringify(JSON.parse(raw), null, 2);
        } catch {
            return raw;
        }
    }

    function formatExactTime(ts: number) {
        return new Date(ts).toLocaleString();
    }
</script>

<div
    class="h-(--tab-content-height) flex flex-col min-w-0 bg-background overflow-hidden"
>
    <!-- Filters -->
    <div
        class="flex flex-wrap justify-between items-center gap-2 px-4 py-2 bg-muted/5"
    >
        <div class="flex gap-2 items-center">
            <div class="relative flex-1 min-w-50 max-w-sm">
                <Search
                    class="absolute left-2.5 top-1/2 -translate-y-1/2 h-3.5 w-3.5 text-muted-foreground"
                />
                <Input
                    bind:value={search}
                    placeholder="Search action, summary, user, queue..."
                    class="h-8 pl-8 text-base min-w-90"
                />
            </div>

            <select
                bind:value={connectionId}
                class="h-8 rounded-md border border-input bg-background px-2.5 text-sm text-foreground outline-none focus:ring-2 focus:ring-ring"
                aria-label="Filter by connection"
            >
                <option value="">All Connections</option>
                {#each connections as conn (conn.id)}
                    <option value={conn.id}>{conn.name}</option>
                {/each}
            </select>

            <Input
                bind:value={queueFilter}
                placeholder="Filter by queue..."
                class="h-8 w-44 text-base"
            />

            <select
                bind:value={resourceType}
                class="h-8 rounded-md border border-input bg-background px-2.5 text-sm text-foreground outline-none focus:ring-2 focus:ring-ring"
                aria-label="Filter by resource"
            >
                {#each RESOURCE_OPTIONS as option}
                    <option value={option.value}>{option.label}</option>
                {/each}
            </select>

            {#if hasActiveFilters}
                <Button
                    size="sm"
                    variant="destructive"
                    class="h-8 px-2 text-base"
                    onclick={resetFilters}
                >
                    <X class="h-3.5 w-3.5" />
                    Reset
                </Button>
            {/if}
        </div>

        <div class="flex items-center gap-2">
            <Button
                size="sm"
                variant="outline"
                class="h-8 px-2.5 text-base"
                disabled={isFetching}
                onclick={() => void logsQuery.refetch()}
            >
                <RefreshCcw
                    class={cn("h-3.5 w-3.5", isFetching && "animate-spin")}
                />
                Refresh
            </Button>

            <Button
                size="sm"
                variant="outline"
                class="h-8 px-2.5 text-base text-destructive hover:text-destructive hover:bg-destructive/10"
                disabled={isClearing || totalCount === 0}
                onclick={() =>
                    void clearLogs(activeWorkspace.data?.id).catch(() => {})}
            >
                {#if isClearing}
                    <LoaderCircle class="h-3.5 w-3.5 animate-spin" />
                {:else}
                    <Trash2 class="h-3.5 w-3.5" />
                {/if}
                Clear Logs
            </Button>
        </div>
    </div>

    <Separator />

    <!-- Resizable Main Area: Table + Side Metadata Panel -->
    <Resizable.PaneGroup
        direction="horizontal"
        class="flex-1 min-h-0 min-w-0"
        onLayoutChange={(sizes) => {
            if (sizes[1] !== undefined && selectedEntry) {
                detailViewSize = sizes[1];
            }
        }}
    >
        <Resizable.Pane class="relative flex flex-col min-w-0 min-h-0">
            <div class="relative flex flex-col flex-1 min-h-0">
                <InfiniteScanLoader loading={isFetching} />

                <!-- Sticky Header -->
                <div
                    class={cn(
                        gridClass,
                        "shrink-0 bg-background text-sm uppercase tracking-wide text-muted-foreground border-b-2 border-border font-semibold",
                    )}
                >
                    <div class="px-3 py-2.5 whitespace-nowrap">Time</div>
                    {#if runtime.isWeb}
                        <div class="px-3 py-2.5 truncate">Actor</div>
                    {/if}
                    <div class="px-3 py-2.5">Action</div>
                    <div class="px-3 py-2.5 truncate">Target</div>
                    <div class="px-3 py-2.5">Summary</div>
                </div>

                <!-- Virtualized Scroll Body -->
                <div bind:this={scrollRef} class="flex-1 overflow-auto min-h-0">
                    {#if logsQuery.isError}
                        <div class="p-6 text-sm text-destructive">
                            {logsQuery.error?.message ||
                                "Failed to load audit logs"}
                        </div>
                    {:else if !logsQuery.isLoading && items.length === 0}
                        <div class="p-10 text-center space-y-1">
                            <p class="text-sm text-muted-foreground">
                                {hasActiveFilters
                                    ? "No audit log entries match your filters."
                                    : "No actions recorded yet."}
                            </p>
                            <p class="text-base text-muted-foreground/70">
                                Actions performed on queues, jobs, connections,
                                folders, and workspaces will appear here.
                            </p>
                        </div>
                    {:else if items.length > 0 && $rowVirtualizer}
                        <div
                            class="relative w-full"
                            style="height: {$rowVirtualizer.getTotalSize()}px;"
                        >
                            {#each $rowVirtualizer.getVirtualItems() as virtualRow (virtualRow.key)}
                                {@const isLoaderRow =
                                    virtualRow.index >= items.length}
                                {#if isLoaderRow}
                                    <div
                                        class="absolute top-0 left-0 w-full flex items-center justify-center gap-2 py-3 text-sm text-muted-foreground"
                                        style="height: {virtualRow.size}px; transform: translateY({virtualRow.start}px);"
                                    >
                                        <LoaderCircle
                                            class="h-4 w-4 animate-spin"
                                        />
                                        <span>Loading more entries...</span>
                                    </div>
                                {:else}
                                    {@const entry = items[virtualRow.index]}
                                    <div
                                        role="button"
                                        tabindex="0"
                                        class={cn(
                                            gridClass,
                                            "absolute top-0 left-0 w-full cursor-pointer border-b border-border/30 hover:bg-muted/30 transition-colors",
                                            selectedEntryId === entry.id &&
                                                "bg-card hover:bg-card",
                                        )}
                                        style="height: {virtualRow.size}px; transform: translateY({virtualRow.start}px);"
                                        onclick={() => openEntry(entry.id)}
                                        onkeydown={(e) => {
                                            if (
                                                e.key === "Enter" ||
                                                e.key === " "
                                            ) {
                                                e.preventDefault();
                                                openEntry(entry.id);
                                            }
                                        }}
                                    >
                                        <div
                                            class="px-3 py-2 font-mono text-base text-muted-foreground whitespace-nowrap truncate"
                                            title={formatExactTime(
                                                entry.createdAt,
                                            )}
                                        >
                                            {timeAgo(entry.createdAt)}
                                        </div>
                                        {#if runtime.isWeb}
                                            <div
                                                class="px-3 py-2 text-base text-foreground truncate"
                                            >
                                                {entry.userEmail}
                                            </div>
                                        {/if}
                                        <div
                                            class="px-3 py-2 whitespace-nowrap overflow-hidden"
                                        >
                                            <span
                                                class={cn(
                                                    "inline-flex items-center rounded border px-1.5 py-0.5 font-mono text-sm font-semibold max-w-full truncate",
                                                    actionBadgeClass(
                                                        entry.action,
                                                    ),
                                                )}
                                            >
                                                {entry.action}
                                            </span>
                                        </div>
                                        <div
                                            class="px-3 py-2 font-mono text-base text-muted-foreground truncate"
                                        >
                                            {#if entry.connectionName || entry.queueName}
                                                {entry.connectionName ||
                                                    "—"}{#if entry.queueName}
                                                    <span class="opacity-50">
                                                        /
                                                    </span><span
                                                        class="text-foreground"
                                                    >
                                                        {entry.queueName}
                                                    </span>
                                                {/if}
                                            {:else}
                                                <span class="opacity-60">
                                                    —
                                                </span>
                                            {/if}
                                        </div>
                                        <div
                                            class="px-3 py-2 text-base text-foreground min-w-0"
                                        >
                                            <Tooltip>
                                                <TooltipTrigger>
                                                    {#snippet child({ props })}
                                                        <span
                                                            {...props}
                                                            class="block truncate"
                                                        >
                                                            {entry.summary}
                                                        </span>
                                                    {/snippet}
                                                </TooltipTrigger>
                                                <TooltipContent
                                                    class="max-w-md max-h-48 overflow-auto break-words"
                                                >
                                                    {entry.summary}
                                                </TooltipContent>
                                            </Tooltip>
                                        </div>
                                    </div>
                                {/if}
                            {/each}
                        </div>
                    {:else}
                        <div
                            class="p-8 text-center text-base text-muted-foreground"
                        >
                            Loading audit logs...
                        </div>
                    {/if}
                </div>
            </div>

            <!-- Footer -->
            <div
                class="flex flex-wrap items-center justify-between gap-2 px-4 py-2 border-t border-border/40 bg-muted/10 text-base text-muted-foreground"
            >
                <span class="font-mono">
                    Showing {items.length.toLocaleString()} of {totalCount.toLocaleString()}
                    entries
                </span>

                {#if logsQuery.isFetchingNextPage}
                    <span class="inline-flex items-center gap-1.5 text-sm">
                        <LoaderCircle class="h-3.5 w-3.5 animate-spin" />
                        Loading more...
                    </span>
                {/if}
            </div>
        </Resizable.Pane>

        {#if selectedEntry && detailViewSize > 0}
            <Resizable.Handle
                class={cn(
                    "rounded-full",
                    isHandlerActive && "border-primary border-2",
                )}
                onmousedown={() => (isHandlerActive = true)}
                onmouseup={() => (isHandlerActive = false)}
            />
            <Resizable.Pane
                defaultSize={detailViewSize}
                class="min-w-0 p-3 border-s-2 border-card flex flex-col gap-3 overflow-y-auto"
            >
                <div class="flex items-start justify-between gap-2">
                    <div class="min-w-0 space-y-4">
                        <span
                            class={cn(
                                "inline-flex items-center rounded border px-2 py-0.5 font-mono text-base font-medium",
                                actionBadgeClass(selectedEntry.action),
                            )}
                        >
                            {selectedEntry.action}
                        </span>
                        <p class="text-sm font-medium text-foreground">
                            {selectedEntry.summary}
                        </p>
                    </div>
                    <Button
                        size="icon"
                        variant="ghost"
                        class="size-7 shrink-0"
                        onclick={closePanel}
                        aria-label="Close metadata panel"
                    >
                        <X class="h-4 w-4" />
                    </Button>
                </div>

                <Separator />
                <div
                    class="grid grid-cols-2 gap-x-3 gap-y-2 rounded-md p-3 text-base"
                >
                    <div>
                        <div class="text-muted-foreground">Time</div>
                        <div class="font-mono text-foreground">
                            {formatExactTime(selectedEntry.createdAt)}
                        </div>
                    </div>
                    {#if runtime.isWeb}
                        <div>
                            <div class="text-muted-foreground">Actor</div>
                            <div class="text-foreground truncate">
                                {selectedEntry.userEmail}
                            </div>
                        </div>
                    {/if}
                    <div>
                        <div class="text-muted-foreground">Connection</div>
                        <div class="font-mono text-foreground truncate">
                            {selectedEntry.connectionName || "—"}
                        </div>
                    </div>
                    <div>
                        <div class="text-muted-foreground">Queue</div>
                        <div class="font-mono text-foreground truncate">
                            {selectedEntry.queueName || "—"}
                        </div>
                    </div>
                    <div>
                        <div class="text-muted-foreground">Resource</div>
                        <div class="font-mono text-foreground">
                            {selectedEntry.resourceType}{#if selectedEntry.resourceId}
                                <span class="text-muted-foreground">
                                    ({selectedEntry.resourceId})
                                </span>
                            {/if}
                        </div>
                    </div>
                </div>

                <Separator />

                <div class="flex flex-col gap-1.5 min-h-0 flex-1">
                    <div
                        class="text-base font-medium uppercase tracking-wide text-muted-foreground"
                    >
                        Metadata
                    </div>
                    {#key selectedEntry.id}
                        <DataEditor
                            class="h-[48vh] rounded-md"
                            value={formatMetadata(selectedEntry.metadata)}
                            readOnly={true}
                        />
                    {/key}
                </div>
            </Resizable.Pane>
        {/if}
    </Resizable.PaneGroup>
</div>
