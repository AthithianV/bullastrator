<script lang="ts">
    import * as Resizable from "ui/resizable";
    import * as Scroll from "ui/scroll-area/index";
    import Separator from "ui/separator/separator.svelte";

    import { dndzone } from "svelte-dnd-action";
    import { flip } from "svelte/animate";
    import { untrack } from "svelte";

    import {
        setFolderState,
        useFolderState,
    } from "../store/folder.context.svelte";
    import { Input } from "shared/components/ui/input";
    import {
        useGetAllQueues,
        useGetAllQueuesByConnection,
    } from "queue/hooks/queue.hooks";
    import Checkbox from "shared/components/ui/checkbox/checkbox.svelte";
    import {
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

    const queuesQuery = useGetAllQueuesByConnection(folderState.connectionId);
    const folderQueueQuery = useGetQueuesOfFolder();
    const folderQuery = useGetFolderById();

    const canEdit = $derived(
        !isAllQueuesFolder &&
            (!runtime.isWeb ||
                session.data?.role === "GLOBAL_ADMIN" ||
                folderQuery.data?.role === "ADMIN" ||
                folderQuery.data?.role === "EDITOR"),
    );

    const { mutateAsync: reorderFolderQueues } = useReorderFolderQueues();

    let queueIdSet = $derived(
        new Set((folderQueueQuery.data ?? []).map((q) => q.id)),
    );
    let queueEditPanel = $state(0);

    $effect(() => {
        if (!canEdit) {
            queueEditPanel = 0;
            return;
        }
        if (!isAllQueuesFolder && folderQueueQuery.data?.length === 0) {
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
    const visibleFolderQueues = $derived(
        (folderQueueQuery.data ?? []).filter((q) =>
            q.queueName
                .toLowerCase()
                .includes(folderSearchKeyword.toLowerCase()),
        ),
    );
    const flipDurationMs = 300;

    function handleDndConsider(e: CustomEvent) {
        if (isAllQueuesFolder || !canEdit) return;
        folderQueueQuery.data = e.detail.items;
    }

    function handleDndFinalize(e: CustomEvent) {
        if (isAllQueuesFolder || !canEdit) return;
        folderQueueQuery.data = e.detail.items;

        reorderFolderQueues({
            folderId: folderState.tabId,
            orderedQueueIds: e.detail.items.map((i: any) => i.id),
        });
    }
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
            <InfiniteScanLoader
                loading={folderQueueQuery.isFetching ||
                    (isAllQueuesFolder && isConnectionSyncing)}
            />
            <Scroll.ScrollArea class="h-full @container">
                <div class="flex flex-col gap-4">
                    <div class="flex flex-col gap-2">
                        {#if isAllQueuesFolder && isConnectionSyncing}
                            <div
                                class="flex items-center gap-2 rounded-md border border-border/60 bg-muted/40 px-3 py-2 text-xs text-muted-foreground"
                            >
                                <LoaderCircle
                                    class="h-3.5 w-3.5 shrink-0 animate-spin text-primary"
                                />
                                <span>
                                    Scanning Redis for queues… {folderQueueQuery
                                        .data?.length ?? 0} found so far. You can
                                    switch tabs while this runs.
                                </span>
                            </div>
                        {/if}
                        {#if !folderQueueQuery.data || folderQueueQuery.data?.length === 0}
                            {#if !(isAllQueuesFolder && isConnectionSyncing)}
                                <p
                                    class="text-sm text-muted-foreground/50 italic mx-auto"
                                >
                                    {isAllQueuesFolder
                                        ? "No queues found."
                                        : "No queues added yet."}
                                </p>
                            {/if}
                        {/if}
                        <ul
                            data-folder-queue-grid
                            class="grid @[1600px]:grid-cols-5 @[1200px]:grid-cols-4 @[900px]:grid-cols-3 @[600px]:grid-cols-2 grid-cols-1 gap-2 p-2"
                            use:dndzone={{
                                items: folderQueueQuery.data ?? [],
                                flipDurationMs,
                                dragDisabled: isAllQueuesFolder || !canEdit,
                                dropFromOthersDisabled:
                                    isAllQueuesFolder || !canEdit,
                                dropTargetStyle: { outline: "none" },
                            }}
                            onconsider={handleDndConsider}
                            onfinalize={handleDndFinalize}
                        >
                            {#each visibleFolderQueues as queue (queue.id)}
                                <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
                                <li
                                    data-folder-queue-card
                                    aria-label={queue.queueName}
                                    tabindex="0"
                                    onkeydowncapture={handleQueueCardKeydown}
                                    class="text-sm rounded-md h-full focus:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                                    animate:flip={{ duration: flipDurationMs }}
                                >
                                    <QueueJobCount {queue} />
                                </li>
                            {/each}
                        </ul>
                    </div>
                </div>
                <Scroll.Scrollbar orientation="vertical" />
            </Scroll.ScrollArea>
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
