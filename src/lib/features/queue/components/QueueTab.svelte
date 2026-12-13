<script lang="ts">
    import * as Resizable from "ui/resizable";
    import * as Scroll from "ui/scroll-area/index";

    import JobList from "job/components/JobList.svelte";
    import JobView from "job/components/JobView.svelte";

    import type { QueueTabParams } from "queue/interface/queue.types";
    import {
        setQueueState,
        useQueueState,
    } from "queue/store/queueContext.svelte";
    import { onDestroy, untrack } from "svelte";
    import { useGetTabById, useUpdateTab } from "tabs/hooks/tab.hooks";
    import Separator from "ui/separator/separator.svelte";
    import { cn } from "utils";
    import QueueStatusbar from "./QueueStatusbar.svelte";
    import QueueToolbar from "./QueueToolbar.svelte";

    const { tabParams, tabId }: { tabParams: QueueTabParams; tabId: string } =
        $props();

    const initialTabId = untrack(() => tabId);
    const initialTabParams = untrack(() => tabParams);
    setQueueState(initialTabId, initialTabParams);

    let queueState = useQueueState();
    const { mutateAsync: updateTab } = useUpdateTab();
    const tabQuery = useGetTabById(() => tabId);

    let lastSavedSerialized = JSON.stringify(untrack(() => queueState.toJSON()));
    let pendingParams: QueueTabParams | null = null;
    let pendingTimer: ReturnType<typeof setTimeout> | null = null;

    function persistParams(params: QueueTabParams) {
        const serialized = JSON.stringify(params);
        if (serialized === lastSavedSerialized) return;
        lastSavedSerialized = serialized;
        void updateTab({
            id: initialTabId,
            data: { params },
        });
    }

    $effect(() => {
        const externalParams = tabQuery.data?.params;
        if (!externalParams || externalParams.type !== "QUEUE") return;

        // Avoid overwriting unsaved local edits with a stale cache snapshot.
        if (pendingParams !== null) return;

        const serializedExternal = JSON.stringify(externalParams);
        if (serializedExternal !== lastSavedSerialized) {
            queueState.hydrate(externalParams);
            lastSavedSerialized = JSON.stringify(untrack(() => queueState.toJSON()));
        }
    });

    $effect(() => {
        const dataToSave = queueState.toJSON();
        const serialized = JSON.stringify(dataToSave);

        if (serialized === lastSavedSerialized) {
            pendingParams = null;
            if (pendingTimer) {
                clearTimeout(pendingTimer);
                pendingTimer = null;
            }
            return;
        }

        pendingParams = dataToSave;
        pendingTimer = setTimeout(() => {
            const toFlush = pendingParams;
            pendingParams = null;
            pendingTimer = null;
            if (toFlush) {
                persistParams(toFlush);
            }
        }, 300);

        return () => {
            if (pendingTimer) {
                clearTimeout(pendingTimer);
                pendingTimer = null;
            }
        };
    });

    onDestroy(() => {
        if (pendingTimer) {
            clearTimeout(pendingTimer);
            pendingTimer = null;
        }
        if (pendingParams) {
            const toFlush = pendingParams;
            pendingParams = null;
            persistParams(toFlush);
        }
    });
    let isHandlerActive = $state(false);
</script>

<div
    class="h-(--tab-content-height) flex flex-col overflow-x-auto no-scrollbar min-w-0"
>
    <QueueStatusbar />
    <Separator />

    <QueueToolbar />
    <Separator />

    <Resizable.PaneGroup
        direction="horizontal"
        onLayoutChange={(sizes) => {
            if (sizes[1] !== undefined) {
                queueState.active.jobViewSize = sizes[1];
            }
        }}
        class="min-w-0"
    >
        <Resizable.Pane class="relative min-w-0">
            <Scroll.ScrollArea>
                <JobList />
                <Scroll.Scrollbar orientation="horizontal" />
            </Scroll.ScrollArea>
        </Resizable.Pane>

        {#if queueState.active.jobViewSize > 0}
            <Resizable.Handle
                class={cn(
                    "rounded-full",
                    isHandlerActive && "border-primary border-2",
                )}
                onmousedown={() => (isHandlerActive = true)}
                onmouseup={() => (isHandlerActive = false)}
            />
            <Resizable.Pane
                defaultSize={queueState.active.jobViewSize}
                class="min-w-0 p-2 border-s-2 border-card"
            >
                <JobView />
            </Resizable.Pane>
        {/if}
    </Resizable.PaneGroup>
</div>
