<script lang="ts">
    import * as Resizable from "ui/resizable";
    import * as Scroll from "ui/scroll-area/index";
    import Separator from "ui/separator/separator.svelte";

    import {
        createVirtualizer,
        type SvelteVirtualizer,
    } from "@tanstack/svelte-virtual";
    import { dndzone } from "svelte-dnd-action";
    import { flip } from "svelte/animate";
    import { untrack } from "svelte";
    import { get, type Readable } from "svelte/store";

    import {
        setFolderState,
        useFolderState,
    } from "../store/folder.context.svelte";
    import { Input } from "shared/components/ui/input";
    import {
        useGetAllQueues,
        useGetAllQueuesByConnection,
    } from "queue/hooks/queue.hooks";
    import type { ReadQueueWithCounts } from "queue/interface/queue.types";
    import Checkbox from "shared/components/ui/checkbox/checkbox.svelte";
    import {
        FOLDER_QUEUE_PAGE_SIZE,
        useGetAllFolders,
        useGetFolderById,
        useGetQueuesOfFolder,
        useReorderFolderQueues,
        useToggleQueueInFolder,
    } from "../hooks/folder.hooks.svelte";
    import QueueJobCount from "./QueueJobCount.svelte";
    import { LoaderCircle, Search, X } from "@lucide/svelte";
    import Button from "shared/components/ui/button/button.svelte";
    import type { FolderTabParams } from "../interface/folder.types";
    import InfiniteScanLoader from "shared/components/loaders/InfiniteScanLoader.svelte";
    import FolderToolbar from "./FolderToolbar.svelte";
    import { useFolderShortcuts } from "../hooks/folder.shortcuts.svelte";
    import { useGetSession } from "$lib/features/user/hooks/user.hooks";
    import { runtime } from "shared/runtime";
    import { queueStore } from "queue/store/queueStore.svelte";
    import { useDebounce } from "shared/hooks/useDebounce.svelte";

    const {
        tabParams,
        tabId,
    }: {
        tabParams: FolderTabParams;
        tabId: string;
    } = $props();

    const initialTabId = untrack(() => tabId);
    const initialTabParams = untrack(() => tabParams);
    setFolderState(initialTabId, initialTabParams);

    const folderState = useFolderState();
    const session = useGetSession();
    const allConnectionsQuery = useGetAllQueues();
    const currentConnection = $derived(
        allConnectionsQuery.data?.find(
            (conn) => conn.id === folderState.connectionId,
        ),
    );
    const isAllQueuesFolder = $derived(
        folderState.tabId === folderState.connectionId,
    );
    const isConnectionSyncing = $derived(
        queueStore.isConnectionSyncing(
            folderState.connectionId,
            Boolean(currentConnection?.isSyncing),
        ),
    );
    let folderSearchKeyword = $state("");
    let sidebarSearchKeyword = $state("");
    let showSearch = $state(false);
    let searchInput = $state<HTMLInputElement | null>(null);
    let folderContainer = $state<HTMLDivElement | null>(null);

    const debouncedFolderSearch = useDebounce(
        () => folderSearchKeyword.trim(),
        250,
    );
    const hasSearch = $derived(debouncedFolderSearch().length > 0);

    const queuesQuery = useGetAllQueuesByConnection(folderState.connectionId);
    const allFoldersQuery = useGetAllFolders(folderState.connectionId);
    const folderQueueQuery = useGetQueuesOfFolder(debouncedFolderSearch);
    const folderQuery = useGetFolderById();

    const loadedQueues = $derived(
        folderQueueQuery.data?.pages.flatMap((page) => page.items) ?? [],
    );
    const totalQueues = $derived(folderQueueQuery.data?.pages[0]?.total ?? 0);

    const canEdit = $derived(
        !isAllQueuesFolder &&
            (!runtime.isWeb ||
                session.data?.role === "GLOBAL_ADMIN" ||
                folderQuery.data?.role === "ADMIN" ||
                folderQuery.data?.role === "EDITOR"),
    );

    const canReorder = $derived(
        canEdit &&
            !isAllQueuesFolder &&
            !hasSearch &&
            !folderQueueQuery.hasNextPage &&
            totalQueues <= FOLDER_QUEUE_PAGE_SIZE,
    );

    const { mutateAsync: reorderFolderQueues } = useReorderFolderQueues();

    // Use the folder's full metadata list so checkboxes stay accurate when only
    // a subset of queue pages has been loaded into the grid.
    const currentFolderMembership = $derived(
        allFoldersQuery.data?.find((f) => f.id === folderState.tabId)?.queues,
    );
    let queueIdSet = $derived(
        new Set(
            (currentFolderMembership ?? loadedQueues).map((q) => q.id),
        ),
    );
    let queueEditPanel = $state(0);

    // Local ordered copy used only by svelte-dnd-action on small editable folders
    let localOrderedQueues = $state<ReadQueueWithCounts[]>([]);
    $effect(() => {
        localOrderedQueues = loadedQueues;
    });

    $effect(() => {
        if (!canEdit) {
            queueEditPanel = 0;
            return;
        }
        if (
            !isAllQueuesFolder &&
            !hasSearch &&
            folderQueueQuery.isSuccess &&
            totalQueues === 0
        ) {
            queueEditPanel = 30;
        }
    });

    const { mutateAsync: toggleQueue } = useToggleQueueInFolder();

    $effect(() => {
        if (folderQuery.data) {
            folderState.folderName = folderQuery.data.title;
        }
    });

    $effect(() => {
        if (showSearch) {
            searchInput?.focus();
        }
    });

    const onSearch = () => {
        showSearch = !showSearch;
        if (!showSearch) {
            folderSearchKeyword = "";
        }
    };

    const { handleQueueCardKeydown } = useFolderShortcuts({
        tabId: () => tabId,
        isAllQueuesFolder: () => isAllQueuesFolder,
        canEdit: () => canEdit,
        folderContainer: () => folderContainer,
        searchInput: () => searchInput,
        onSearch,
        onEdit: () => {
            if (canEdit) {
                queueEditPanel = queueEditPanel === 0 ? 30 : 0;
            }
        },
        onRefresh: () => void folderQueueQuery.refetch(),
        onEscape: () => {
            showSearch = false;
            queueEditPanel = 0;
        },
    });

    const filteredQueues = $derived(
        (queuesQuery.data ?? []).filter((q) =>
            q.queueName
                .toLowerCase()
                .includes(sidebarSearchKeyword.toLowerCase()),
        ),
    );
    const flipDurationMs = 300;

    function handleDndConsider(e: CustomEvent) {
        if (!canReorder) return;
        localOrderedQueues = e.detail.items;
    }

    function handleDndFinalize(e: CustomEvent) {
        if (!canReorder) return;
        localOrderedQueues = e.detail.items;

        reorderFolderQueues({
            folderId: folderState.tabId,
            orderedQueueIds: e.detail.items.map((i: ReadQueueWithCounts) => i.id),
        });
    }

    // --- Virtualized grid state (used for large folders, All Queues, or search) ---
    let scrollRef = $state<HTMLDivElement | null>(null);
    let containerWidth = $state(0);
    let rowVirtualizer = $state<Readable<
        SvelteVirtualizer<HTMLDivElement, Element>
    > | null>(null);

    const columnCount = $derived(
        containerWidth >= 1600
            ? 5
            : containerWidth >= 1200
              ? 4
              : containerWidth >= 900
                ? 3
                : containerWidth >= 600
                  ? 2
                  : 1,
    );

    const virtualRows = $derived.by(() => {
        const cols = columnCount;
        const rows: ReadQueueWithCounts[][] = [];
        for (let i = 0; i < loadedQueues.length; i += cols) {
            rows.push(loadedQueues.slice(i, i + cols));
        }
        return rows;
    });

    const virtualRowCount = $derived(
        folderQueueQuery.hasNextPage
            ? virtualRows.length + 1
            : virtualRows.length,
    );

    // Create virtualizer & observe container resize for responsive columns
    $effect(() => {
        if (!scrollRef) {
            rowVirtualizer = null;
            return;
        }

        const el = scrollRef;
        containerWidth = el.clientWidth;

        if (!rowVirtualizer) {
            rowVirtualizer = createVirtualizer({
                count: untrack(() => virtualRowCount),
                getScrollElement: () => scrollRef,
                estimateSize: () => 136,
                overscan: 4,
            });
        }

        const ro = new ResizeObserver(() => {
            containerWidth = el.clientWidth;
            if (rowVirtualizer) {
                get(rowVirtualizer).measure();
            }
        });

        ro.observe(el);
        return () => ro.disconnect();
    });

    // Keep virtualizer row count synced with loaded queues and column changes
    $effect(() => {
        const count = virtualRowCount;
        const _cols = columnCount;
        if (rowVirtualizer && scrollRef) {
            const instance = get(rowVirtualizer);
            untrack(() => {
                instance.setOptions({
                    count,
                    getScrollElement: () => scrollRef!,
                    estimateSize: () => 136,
                    overscan: 4,
                });
                instance.measure();
            });
        }
    });

    // Reset scroll position when search query changes
    $effect(() => {
        void debouncedFolderSearch();
        if (scrollRef) {
            scrollRef.scrollTop = 0;
        }
    });

    // Automatic infinite scroll when near the bottom
    $effect(() => {
        if (
            !$rowVirtualizer ||
            !folderQueueQuery.hasNextPage ||
            folderQueueQuery.isFetchingNextPage
        ) {
            return;
        }

        const virtualItems = $rowVirtualizer.getVirtualItems();
        const lastItem = virtualItems[virtualItems.length - 1];
        if (!lastItem) return;

        if (lastItem.index >= virtualRows.length - 2) {
            void folderQueueQuery.fetchNextPage();
        }
    });

    function measureRow(node: HTMLElement, _key: string) {
        const instance = rowVirtualizer ? get(rowVirtualizer) : null;
        instance?.measureElement(node);
        return {
            update() {
                const current = rowVirtualizer ? get(rowVirtualizer) : null;
                current?.measureElement(node);
            },
        };
    }

    const isFetching = $derived(
        folderQueueQuery.isFetching ||
            folderQueueQuery.isFetchingNextPage ||
            (isAllQueuesFolder && isConnectionSyncing),
    );
</script>

<div
    bind:this={folderContainer}
    class="h-(--tab-content-height) flex flex-col overflow-x-auto no-scrollbar min-w-0"
>
    <Separator />

    <Resizable.PaneGroup direction="horizontal" class="min-w-0">
        <Resizable.Pane class="relative min-w-0 p-5" defaultSize={70}>
            <FolderToolbar
                {tabId}
                {tabParams}
                onEdit={canEdit
                    ? () => {
                          queueEditPanel = queueEditPanel === 0 ? 40 : 0;
                      }
                    : undefined}
                {onSearch}
                onRefresh={() => void folderQueueQuery.refetch()}
            />
            {#if showSearch}
                <div
                    class="absolute top-2 left-1/2 z-10 flex w-64 -translate-x-1/2 items-center rounded-md border bg-background px-2"
                >
                    <Search class="h-4 w-4 shrink-0" />
                    <Input
                        bind:ref={searchInput}
                        bind:value={folderSearchKeyword}
                        class="border-none shadow-none dark:bg-transparent"
                        placeholder="Search queues..."
                        type="text"
                    />
                    <Button
                        variant="ghost"
                        size="icon"
                        class="h-7 w-7 shrink-0"
                        aria-label="Close folder search"
                        onclick={() => {
                            showSearch = false;
                            folderSearchKeyword = "";
                        }}
                    >
                        <X class="h-4 w-4" />
                    </Button>
                </div>
            {/if}
            <InfiniteScanLoader loading={isFetching} />

            {#if canReorder}
                <Scroll.ScrollArea class="h-full @container">
                    <div class="flex flex-col gap-4">
                        <div class="flex flex-col gap-2">
                            {#if !folderQueueQuery.isLoading && loadedQueues.length === 0}
                                <p
                                    class="text-sm text-muted-foreground/50 italic mx-auto"
                                >
                                    No queues added yet.
                                </p>
                            {/if}
                            <ul
                                data-folder-queue-grid
                                class="grid @[1600px]:grid-cols-5 @[1200px]:grid-cols-4 @[900px]:grid-cols-3 @[600px]:grid-cols-2 grid-cols-1 gap-2 p-2 pb-14"
                                use:dndzone={{
                                    items: localOrderedQueues,
                                    flipDurationMs,
                                    dragDisabled: false,
                                    dropFromOthersDisabled: false,
                                    dropTargetStyle: { outline: "none" },
                                }}
                                onconsider={handleDndConsider}
                                onfinalize={handleDndFinalize}
                            >
                                {#each localOrderedQueues as queue (queue.id)}
                                    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
                                    <li
                                        data-folder-queue-card
                                        aria-label={queue.queueName}
                                        tabindex="0"
                                        onkeydowncapture={handleQueueCardKeydown}
                                        class="text-sm rounded-md h-full focus:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                                        animate:flip={{
                                            duration: flipDurationMs,
                                        }}
                                    >
                                        <QueueJobCount {queue} />
                                    </li>
                                {/each}
                            </ul>
                        </div>
                    </div>
                    <Scroll.Scrollbar orientation="vertical" />
                </Scroll.ScrollArea>
            {:else}
                <div
                    bind:this={scrollRef}
                    class="h-full overflow-y-auto min-h-0"
                >
                    <div class="flex flex-col gap-2 p-2 pb-14">
                        {#if isAllQueuesFolder && isConnectionSyncing}
                            <div
                                class="flex items-center gap-2 rounded-md border border-border/60 bg-muted/40 px-3 py-2 text-xs text-muted-foreground"
                            >
                                <LoaderCircle
                                    class="h-3.5 w-3.5 shrink-0 animate-spin text-primary"
                                />
                                <span>
                                    Scanning Redis for queues… {totalQueues} found
                                    so far. This will take 5 to 10 minutes. You can switch tabs while this runs.
                                </span>
                            </div>
                        {/if}

                        {#if !folderQueueQuery.isLoading && loadedQueues.length === 0}
                            {#if !(isAllQueuesFolder && isConnectionSyncing)}
                                <p
                                    class="text-sm text-muted-foreground/50 italic mx-auto py-8"
                                >
                                    {hasSearch
                                        ? "No queues match your search."
                                        : isAllQueuesFolder
                                          ? "No queues found."
                                          : "No queues added yet."}
                                </p>
                            {/if}
                        {:else if loadedQueues.length > 0 && $rowVirtualizer}
                            <div
                                data-folder-queue-grid
                                data-folder-queue-columns={columnCount}
                                class="relative w-full"
                                style="height: {$rowVirtualizer.getTotalSize()}px;"
                            >
                                {#each $rowVirtualizer.getVirtualItems() as virtualRow (virtualRow.key)}
                                    {@const isLoaderRow =
                                        virtualRow.index >= virtualRows.length}
                                    {#if isLoaderRow}
                                        <div
                                            data-index={virtualRow.index}
                                            use:measureRow={`${virtualRow.index}:loader`}
                                            class="absolute top-0 left-0 w-full flex items-center justify-center gap-2 py-4 text-xs text-muted-foreground"
                                            style="transform: translateY({virtualRow.start}px);"
                                        >
                                            <LoaderCircle
                                                class="h-4 w-4 animate-spin text-primary"
                                            />
                                            <span>
                                                Loading more queues ({loadedQueues.length}
                                                of {totalQueues})...
                                            </span>
                                        </div>
                                    {:else}
                                        {@const row =
                                            virtualRows[virtualRow.index]}
                                        <ul
                                            data-index={virtualRow.index}
                                            use:measureRow={`${virtualRow.index}:${columnCount}:${row.map((q) => q.id).join(",")}`}
                                            class="absolute top-0 left-0 w-full grid gap-2 pb-2"
                                            style="grid-template-columns: repeat({columnCount}, minmax(0, 1fr)); transform: translateY({virtualRow.start}px);"
                                        >
                                            {#each row as queue (queue.id)}
                                                <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
                                                <li
                                                    data-folder-queue-card
                                                    aria-label={queue.queueName}
                                                    tabindex="0"
                                                    onkeydowncapture={handleQueueCardKeydown}
                                                    class="text-sm rounded-md h-full focus:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                                                >
                                                    <QueueJobCount {queue} />
                                                </li>
                                            {/each}
                                        </ul>
                                    {/if}
                                {/each}
                            </div>

                            {#if !folderQueueQuery.hasNextPage && totalQueues > FOLDER_QUEUE_PAGE_SIZE}
                                <p
                                    class="text-center text-xs text-muted-foreground/70 pt-2"
                                >
                                    Showing {loadedQueues.length} of {totalQueues}
                                    queues
                                </p>
                            {/if}
                        {/if}
                    </div>
                </div>
            {/if}
        </Resizable.Pane>

        {#if canEdit && queueEditPanel > 0 && !isAllQueuesFolder}
            <Resizable.Handle class="bg-background hover:bg-primary" />

            <Resizable.Pane
                class="min-w-0 p-2 ps-0 py-4"
                defaultSize={queueEditPanel}
            >
                <Scroll.ScrollArea class="h-full bg-card rounded-sm p-4">
                    <div class="flex flex-col gap-2">
                        <div class="sticky top-0 z-100">
                            <div class=" flex items-center justify-between">
                                <div
                                    class="flex items-center bg-background border px-2 rounded-[5px] max-lg:hidden w-full"
                                >
                                    <Search class="h-4 w-4" />
                                    <Input
                                        bind:value={sidebarSearchKeyword}
                                        class="dark:bg-transparent border-none shadow-none w-full! py-0"
                                        placeholder="Search..."
                                        type="text"
                                    />
                                </div>
                            </div>
                        </div>

                        <div class="flex flex-col gap-1">
                            {#each filteredQueues as queue}
                                {@const isChecked = queueIdSet.has(queue.id)}
                                <label
                                    class="flex items-center gap-2 p-2 px-4 rounded-md hover:bg-background cursor-pointer transition-colors"
                                >
                                    <Checkbox
                                        checked={isChecked}
                                        onCheckedChange={() =>
                                            toggleQueue({
                                                queueId: queue.id,
                                                folderId: folderState.tabId,
                                            })}
                                        class="w-4 h-4 rounded border-gray-300 text-primary focus:ring-primary"
                                    />
                                    <span class="text-sm font-medium">
                                        {queue.queueName}
                                    </span>
                                </label>
                            {/each}
                        </div>
                    </div>
                    <Scroll.Scrollbar orientation="vertical" />
                </Scroll.ScrollArea>
            </Resizable.Pane>
        {/if}
    </Resizable.PaneGroup>
</div>
