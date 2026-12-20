<script lang="ts">
    import * as Accordion from "ui/accordion";
    import * as ContextMenu from "ui/context-menu";

    import { ChevronRight, Folder, FolderPen, Trash2 } from "@lucide/svelte";
    import { cn } from "shared/utils";

    import { useDeleteFolder } from "../../folder/hooks/folder.hooks.svelte";
    import { explorerStore } from "$lib/features/explorer/store/explorer.svelte";
    import { queueStore } from "queue/store/queueStore.svelte";
    import { useCreateTab } from "tabs/hooks/tab.hooks";
    import type { ReadFolderWithQueuesModel } from "folder/interface/folder.types";
    import { useGetSession } from "$lib/features/user/hooks/user.hooks";
    import { useGetActiveWorkspace } from "workspace/hooks/workspace.hooks";
    import { runtime } from "shared/runtime";

    const {
        folder,
    }: {
        folder: ReadFolderWithQueuesModel;
    } = $props();

    const session = useGetSession();
    const activeWorkspace = useGetActiveWorkspace();
    const isWorkspaceAdmin = $derived(
        !runtime.isWeb ||
            session.data?.role === "GLOBAL_ADMIN" ||
            activeWorkspace.data?.role === "ADMIN",
    );
    const canEditFolder = $derived(
        isWorkspaceAdmin || folder.role === "EDITOR",
    );

    const { mutateAsync: createTab } = useCreateTab();
    const { mutateAsync: deleteFolder } = useDeleteFolder();
    const isAllQueuesFolder = $derived(folder.id === folder.connectionId);

    async function openFolder(
        e: MouseEvent | Event,
        folderId: string,
        title: string,
    ) {
        e.stopPropagation();
        await createTab({
            id: folderId,
            title: title,
            connectionId: folder.connectionId,
            params: {
                connectionId: folder.connectionId,
                folderName: title,
                type: "FOLDER",
                folderId: folderId,
            },
        });
    }
</script>

{#snippet folderRow(extraProps: Record<string, unknown> = {})}
    <div
        {...extraProps}
        role="button"
        tabindex="0"
        class={cn(
            "ps-6 flex items-center gap-1 w-full group transition-colors folder-group",
            queueStore.makeActive(`${folder.id}-${folder.title}`),
        )}
        onclick={(e) => {
            queueStore.selectFolder(
                folder.id,
                folder.connectionId,
                folder.title,
                isAllQueuesFolder,
            );
            openFolder(e, folder.id, folder.title);
        }}
        oncontextmenu={(e) => {
            queueStore.selectFolder(
                folder.id,
                folder.connectionId,
                folder.title,
                isAllQueuesFolder,
            );
            if (typeof extraProps.oncontextmenu === "function") {
                extraProps.oncontextmenu(e);
            }
        }}
        onkeydown={(e) => {
            if (e.key !== "Enter" && e.key !== " ") return;
            e.preventDefault();
            queueStore.selectFolder(
                folder.id,
                folder.connectionId,
                folder.title,
                isAllQueuesFolder,
            );
            openFolder(e, folder.id, folder.title);
        }}
    >
        <Accordion.Trigger
            class={cn(
                "flex items-center justify-center py-1 p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-700",
                "[&[data-state=open]>svg]:rotate-90 transition-transform",
            )}
            onclick={(e) => e.stopPropagation()}
        >
            <ChevronRight class="w-4 h-4 block" />
        </Accordion.Trigger>

        <div
            class="flex-1 flex justify-between items-center cursor-pointer py-1.5 px-2"
        >
            <div class="flex gap-2 items-center">
                <Folder
                    class="w-4 h-4 shrink-0"
                    fill="currentColor"
                    strokeWidth={2.5}
                />
                <span class="font-semibold truncate">{folder.title}</span>
            </div>
        </div>
    </div>
{/snippet}

{#if canEditFolder && !isAllQueuesFolder}
    <ContextMenu.Root>
        <ContextMenu.Trigger>
            {#snippet child({ props })}
                {@render folderRow(props)}
            {/snippet}
        </ContextMenu.Trigger>
        <ContextMenu.Content>
            <ContextMenu.Item
                onclick={() => {
                    explorerStore.createFolderForConnectionId = null;
                    explorerStore.renameFolderId = folder.id;
                }}
            >
                <FolderPen
                    class="h-4 w-4 [&_path:nth-child(2)]:fill-current"
                    strokeWidth={2.5}
                />
                Rename Folder
            </ContextMenu.Item>
            <ContextMenu.Separator />
            <ContextMenu.Item
                variant="destructive"
                onclick={() => void deleteFolder(folder.id).catch(() => {})}
            >
                <Trash2 class="h-4 w-4" strokeWidth={2.5} />
                Delete Folder
            </ContextMenu.Item>
        </ContextMenu.Content>
    </ContextMenu.Root>
{:else}
    {@render folderRow()}
{/if}
