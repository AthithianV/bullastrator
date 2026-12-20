<script lang="ts">
    import * as Accordion from "ui/accordion";
    import * as ContextMenu from "ui/context-menu";

    import {
        Folder,
        FolderPen,
        FolderPlus,
        History,
        Plus,
        RefreshCcw,
        SquarePen,
        Trash2,
    } from "@lucide/svelte";
    import { cn } from "shared/utils";

    import SidebarWrapper from "components/wrapper/SidebarWrapper.svelte";

    import EmptyConnectionSideBar from "connection/components/EmptyConnectionSideBar.svelte";
    import InfiniteScanLoader from "shared/components/loaders/InfiniteScanLoader.svelte";
    import FolderList from "../../folder/components/FolderList.svelte";
    import ConnectionForm from "$lib/features/connection/components/ConnectionForm.svelte";
    import { useGetAllQueues, useSyncAllQueues } from "queue/hooks/queue.hooks";
    import { useDeleteConnection } from "connection/hooks/connection.hooks";
    import { useDeleteFolder } from "folder/hooks/folder.hooks.svelte";
    import { queueStore } from "queue/store/queueStore.svelte";
    import { explorerStore } from "$lib/features/explorer/store/explorer.svelte";
    import DialogWrapper from "components/wrapper/DialogWrapper.svelte";
    import CreateEditFolder from "folder/components/CreateEditFolder.svelte";
    import Tooltip from "shared/components/ui/tooltip/tooltip.svelte";
    import TooltipTrigger from "shared/components/ui/tooltip/tooltip-trigger.svelte";
    import TooltipContent from "shared/components/ui/tooltip/tooltip-content.svelte";
    import { useGetSession } from "$lib/features/user/hooks/user.hooks";
    import { useGetActiveWorkspace } from "workspace/hooks/workspace.hooks";
    import { useCreateTab } from "tabs/hooks/tab.hooks";
    import { runtime } from "shared/runtime";

    const query = useGetAllQueues();
    const session = useGetSession();
    const activeWorkspace = useGetActiveWorkspace();
    const { mutateAsync: createTab } = useCreateTab();
    const { mutateAsync: syncQueues } = useSyncAllQueues();
    const { mutateAsync: deleteConnection } = useDeleteConnection();
    const { mutateAsync: deleteFolder } = useDeleteFolder();

    let expandedConnections = $state<string[]>([]);
    let addConnectionOpen = $state(false);
    let updateConnectionOpen = $state(false);

    const isWorkspaceAdmin = $derived(
        !runtime.isWeb ||
            session.data?.role === "GLOBAL_ADMIN" ||
            activeWorkspace.data?.role === "ADMIN",
    );

    const selectedConnection = $derived(
        queueStore.activeNodeType === "connection" &&
            queueStore.activeConnectionId
            ? (query.data?.find(
                  (conn) => conn.id === queueStore.activeConnectionId,
              ) ?? null)
            : null,
    );

    const selectedFolderId = $derived(
        queueStore.activeNodeType === "folder" &&
            queueStore.activeFolderId &&
            !queueStore.activeFolderIsDefault
            ? queueStore.activeFolderId
            : null,
    );

    const isSelectedConnectionSyncing = $derived(
        selectedConnection
            ? queueStore.isConnectionSyncing(
                  selectedConnection.id,
                  Boolean(selectedConnection.isSyncing),
              )
            : false,
    );

    const headerActionClass =
        "flex h-6 w-6 items-center justify-center rounded-sm cursor-pointer text-muted-foreground hover:bg-card hover:text-primary disabled:pointer-events-none disabled:opacity-50";

    function addFolderFor(connectionId: string) {
        const connId = connectionId.toString();
        if (!expandedConnections.includes(connId)) {
            expandedConnections = [...expandedConnections, connId];
        }
        explorerStore.renameFolderId = null;
        explorerStore.createFolderForConnectionId = connectionId;
    }

    function handleAddFolder() {
        if (!selectedConnection) return;
        addFolderFor(selectedConnection.id);
    }

    async function syncConnectionById(
        connectionId: string,
        isSyncing: boolean,
    ) {
        if (isSyncing) return;
        await syncQueues(connectionId);
    }

    async function handleSyncConnection() {
        if (!selectedConnection) return;
        await syncConnectionById(
            selectedConnection.id,
            isSelectedConnectionSyncing,
        );
    }

    function handleRenameFolder() {
        if (!selectedFolderId) return;
        explorerStore.createFolderForConnectionId = null;
        explorerStore.renameFolderId = selectedFolderId;
    }

    async function handleOpenAuditLog() {
        const wsId = activeWorkspace.data?.id ?? "default";
        await createTab({
            id: `audit-log-${wsId}`,
            title: "Audit Log",
            connectionId: null,
            params: { type: "AUDIT" },
        });
    }
</script>

{#snippet connectionRow(conn: { id: string; color: string; name: string }, connIsSyncing: boolean)}
    <Accordion.Trigger
        class={cn(
            "flex-1 flex items-center justify-end flex-row-reverse",
            "px-2 py-2",
            "hover:no-underline",
            "cursor-pointer rounded-[2px]",
            "group",
        )}
        onclick={() => {
            queueStore.selectConnection(conn.id);
        }}
        oncontextmenu={() => {
            queueStore.selectConnection(conn.id);
        }}
    >
        <div class="flex-1 flex items-center gap-2">
            <span
                class="h-2 w-2 rounded-full"
                style="background-color: {conn.color};"
            ></span>
            <Folder
                class="w-4 h-4 shrink-0"
                fill="currentColor"
                strokeWidth={2.5}
            />

            <div class="flex-1 flex justify-between items-center">
                <span class="font-semibold truncate">
                    {conn.name}
                </span>
            </div>
        </div>
    </Accordion.Trigger>
    <InfiniteScanLoader loading={connIsSyncing} />
{/snippet}

<SidebarWrapper>
    {#snippet header()}
        <h1 class="font-semibold">Queues</h1>
        {#if isWorkspaceAdmin}
            <div class="flex items-center gap-0.5">
                {#if selectedConnection}
                    <Tooltip>
                        <TooltipTrigger>
                            {#snippet child({ props })}
                                <button
                                    {...props}
                                    type="button"
                                    aria-label="Add Folder"
                                    class={headerActionClass}
                                    onclick={handleAddFolder}
                                >
                                    <FolderPlus
                                        class="h-3.5 w-3.5"
                                        strokeWidth={2.5}
                                    />
                                </button>
                            {/snippet}
                        </TooltipTrigger>
                        <TooltipContent>
                            Add Folder ({selectedConnection.name})
                        </TooltipContent>
                    </Tooltip>

                    <Tooltip>
                        <TooltipTrigger>
                            {#snippet child({ props })}
                                <button
                                    {...props}
                                    type="button"
                                    aria-label="Sync Connection"
                                    disabled={isSelectedConnectionSyncing}
                                    class={headerActionClass}
                                    onclick={handleSyncConnection}
                                >
                                    <RefreshCcw
                                        strokeWidth={2.5}
                                        class={cn(
                                            "h-3.5 w-3.5",
                                            isSelectedConnectionSyncing &&
                                                "animate-spin",
                                        )}
                                    />
                                </button>
                            {/snippet}
                        </TooltipTrigger>
                        <TooltipContent>
                            {isSelectedConnectionSyncing
                                ? `Syncing ${selectedConnection.name}...`
                                : `Sync Connection (${selectedConnection.name})`}
                        </TooltipContent>
                    </Tooltip>

                    <Tooltip>
                        <TooltipTrigger>
                            {#snippet child({ props })}
                                <button
                                    {...props}
                                    type="button"
                                    aria-label="Update Connection"
                                    class={headerActionClass}
                                    onclick={() => (updateConnectionOpen = true)}
                                >
                                    <SquarePen
                                        class="h-3.5 w-3.5 [&_path:nth-child(2)]:fill-current"
                                        strokeWidth={2.5}
                                    />
                                </button>
                            {/snippet}
                        </TooltipTrigger>
                        <TooltipContent>
                            Update Connection ({selectedConnection.name})
                        </TooltipContent>
                    </Tooltip>

                    <Tooltip>
                        <TooltipTrigger>
                            {#snippet child({ props })}
                                <button
                                    {...props}
                                    type="button"
                                    aria-label="Delete Connection"
                                    class={cn(
                                        headerActionClass,
                                        "hover:text-destructive",
                                    )}
                                    onclick={() =>
                                        void deleteConnection(
                                            selectedConnection.id,
                                        ).catch(() => {})}
                                >
                                    <Trash2
                                        class="h-3.5 w-3.5"
                                        strokeWidth={2.5}
                                    />
                                </button>
                            {/snippet}
                        </TooltipTrigger>
                        <TooltipContent>
                            Delete Connection ({selectedConnection.name})
                        </TooltipContent>
                    </Tooltip>
                {:else if selectedFolderId}
                    <Tooltip>
                        <TooltipTrigger>
                            {#snippet child({ props })}
                                <button
                                    {...props}
                                    type="button"
                                    aria-label="Rename Folder"
                                    class={headerActionClass}
                                    onclick={handleRenameFolder}
                                >
                                    <FolderPen
                                        class="h-3.5 w-3.5 [&_path:nth-child(2)]:fill-current"
                                        strokeWidth={2.5}
                                    />
                                </button>
                            {/snippet}
                        </TooltipTrigger>
                        <TooltipContent>Rename Folder</TooltipContent>
                    </Tooltip>

                    <Tooltip>
                        <TooltipTrigger>
                            {#snippet child({ props })}
                                <button
                                    {...props}
                                    type="button"
                                    aria-label="Delete Folder"
                                    class={cn(
                                        headerActionClass,
                                        "hover:text-destructive",
                                    )}
                                    onclick={() =>
                                        void deleteFolder(
                                            selectedFolderId,
                                        ).catch(() => {})}
                                >
                                    <Trash2
                                        class="h-3.5 w-3.5"
                                        strokeWidth={2.5}
                                    />
                                </button>
                            {/snippet}
                        </TooltipTrigger>
                        <TooltipContent>Delete Folder</TooltipContent>
                    </Tooltip>
                {/if}

                <Tooltip>
                    <TooltipTrigger>
                        {#snippet child({ props })}
                            <button
                                {...props}
                                type="button"
                                aria-label="Audit Log"
                                class={headerActionClass}
                                onclick={() => void handleOpenAuditLog()}
                            >
                                <History class="h-3.5 w-3.5" strokeWidth={2.5} />
                            </button>
                        {/snippet}
                    </TooltipTrigger>
                    <TooltipContent>Audit Log</TooltipContent>
                </Tooltip>

                <Tooltip>
                    <TooltipTrigger>
                        {#snippet child({ props })}
                            <button
                                {...props}
                                type="button"
                                aria-label="Add Connection"
                                class={headerActionClass}
                                onclick={() => (addConnectionOpen = true)}
                            >
                                <Plus class="h-4 w-4" strokeWidth={2.5} />
                            </button>
                        {/snippet}
                    </TooltipTrigger>
                    <TooltipContent>Add Connection</TooltipContent>
                </Tooltip>
            </div>
        {/if}
    {/snippet}

    {#snippet content()}
        {#if isWorkspaceAdmin}
            <DialogWrapper
                bind:open={addConnectionOpen}
                showTrigger={false}
                title="Add new Connection"
                description="Complete to add new Connection"
            >
                {#snippet children(onComplete)}
                    <ConnectionForm {onComplete} />
                {/snippet}
            </DialogWrapper>

            {#if selectedConnection}
                <DialogWrapper
                    bind:open={updateConnectionOpen}
                    showTrigger={false}
                    title="Update Connection"
                    description="Update the Redis connection details."
                >
                    {#snippet children(onComplete)}
                        <ConnectionForm
                            connectionId={selectedConnection.id}
                            {onComplete}
                        />
                    {/snippet}
                </DialogWrapper>
            {/if}
        {/if}
        {#if query.isLoading}
            <InfiniteScanLoader />
        {:else if query.isError}
            <div class="flex justify-center items-center h-full py-2">
                <p>Error: {query.error.message}</p>
            </div>
        {:else if query.data && query.data.length === 0}
            <EmptyConnectionSideBar />
        {:else}
            <Accordion.Root
                class="w-full "
                type="multiple"
                bind:value={expandedConnections}
            >
                {#each query.data as conn (conn.id)}
                    {@const connIsSyncing = queueStore.isConnectionSyncing(
                        conn.id,
                        Boolean(conn.isSyncing),
                    )}
                    <Accordion.Item
                        value={conn.id.toString()}
                        class="border-b-0 last:border-b-0 "
                    >
                        {#if isWorkspaceAdmin}
                            <ContextMenu.Root>
                                <ContextMenu.Trigger>
                                    {#snippet child({ props })}
                                        <div
                                            {...props}
                                            class={cn(
                                                "sticky top-9 z-10 bg-background",
                                                queueStore.makeActive(conn.id),
                                            )}
                                        >
                                            {@render connectionRow(
                                                conn,
                                                connIsSyncing,
                                            )}
                                        </div>
                                    {/snippet}
                                </ContextMenu.Trigger>
                                <ContextMenu.Content>
                                    <ContextMenu.Item
                                        onclick={() => addFolderFor(conn.id)}
                                    >
                                        <FolderPlus
                                            class="h-4 w-4"
                                            strokeWidth={2.5}
                                        />
                                        Add Folder
                                    </ContextMenu.Item>
                                    <ContextMenu.Item
                                        disabled={connIsSyncing}
                                        onclick={() =>
                                            void syncConnectionById(
                                                conn.id,
                                                connIsSyncing,
                                            )}
                                    >
                                        <RefreshCcw
                                            strokeWidth={2.5}
                                            class={cn(
                                                "h-4 w-4",
                                                connIsSyncing && "animate-spin",
                                            )}
                                        />
                                        {connIsSyncing
                                            ? "Syncing..."
                                            : "Sync Connection"}
                                    </ContextMenu.Item>
                                    <ContextMenu.Item
                                        onclick={() => {
                                            queueStore.selectConnection(
                                                conn.id,
                                            );
                                            updateConnectionOpen = true;
                                        }}
                                    >
                                        <SquarePen
                                            class="h-4 w-4 [&_path:nth-child(2)]:fill-current"
                                            strokeWidth={2.5}
                                        />
                                        Update Connection
                                    </ContextMenu.Item>
                                    <ContextMenu.Separator />
                                    <ContextMenu.Item
                                        variant="destructive"
                                        onclick={() =>
                                            void deleteConnection(
                                                conn.id,
                                            ).catch(() => {})}
                                    >
                                        <Trash2
                                            class="h-4 w-4"
                                            strokeWidth={2.5}
                                        />
                                        Delete Connection
                                    </ContextMenu.Item>
                                </ContextMenu.Content>
                            </ContextMenu.Root>
                        {:else}
                            <div
                                class={cn(
                                    "sticky top-9 z-10 bg-background",
                                    queueStore.makeActive(conn.id),
                                )}
                            >
                                {@render connectionRow(conn, connIsSyncing)}
                            </div>
                        {/if}
                        {#if isWorkspaceAdmin}
                            <CreateEditFolder connectionId={conn.id} />
                        {/if}
                        <Accordion.Content class={cn("pl-0")}>
                            <FolderList
                                connectionId={conn.id}
                                isExpanded={expandedConnections.includes(
                                    conn.id.toString(),
                                )}
                            />
                        </Accordion.Content>
                    </Accordion.Item>
                {/each}
            </Accordion.Root>
        {/if}
    {/snippet}
</SidebarWrapper>
