<script lang="ts">
    import JobExportData from "$lib/features/job/components/JobExportData.svelte";
    import ObliterateQueueDialog from "./ObliterateQueueDialog.svelte";
    import QueueMetricsDialog from "./QueueMetricsDialog.svelte";
    import QueueWorkersDialog from "./QueueWorkersDialog.svelte";
    import {
        ArrowBigUpDash,
        Asterisk,
        Filter,
        Pause,
        Play,
        RefreshCcw,
        RotateCcw,
        Shredder,
        Trash2,
    } from "@lucide/svelte";
    import JobActionButton from "job/components/JobActionButton.svelte";
    import JobForm from "job/components/JobForm.svelte";
    import JobSearch from "job/components/JobSearch.svelte";
    import {
        useDeleteJobs,
        useGetJobsInQueues,
        usePromoteJobs,
        useRefetchJobsinQueue,
        useRetryJob,
    } from "job/hooks/job.hooks.svelte";
    import {
        useGetAllQueues,
        useGetQueuesDetails,
        usePauseQueue,
    } from "queue/hooks/queue.hooks";
    import { useQueueState } from "queue/store/queueContext.svelte";
    import Spinner from "shared/components/ui/spinner/spinner.svelte";
    import { cn } from "tailwind-variants";
    import * as ButtonGroup from "ui/button-group/index";
    import Button from "ui/button/button.svelte";
    import * as DropdownMenu from "ui/dropdown-menu/index";
    import * as Scroll from "ui/scroll-area/index";
    import TooltipContent from "ui/tooltip/tooltip-content.svelte";
    import TooltipTrigger from "ui/tooltip/tooltip-trigger.svelte";
    import Tooltip from "ui/tooltip/tooltip.svelte";
    import { useQueueShortcuts } from "../hooks/queue.shortcuts.svelte";
    import { globalStore } from "shared/stores/global.svelte";
    import { useGetSession } from "$lib/features/user/hooks/user.hooks";
    import { runtime } from "shared/runtime";

    let queueState = useQueueState();
    const session = useGetSession();
    const queuesQuery = useGetAllQueues();
    const currentConnection = $derived(
        queuesQuery.data?.find((conn) => conn.id === queueState.connectionId),
    );
    const queueDetailsQuery = useGetQueuesDetails();
    const canEdit = $derived(
        !runtime.isWeb ||
            session.data?.role === "GLOBAL_ADMIN" ||
            queueDetailsQuery.data?.role === "ADMIN" ||
            queueDetailsQuery.data?.role === "EDITOR",
    );

    const { mutateAsync: retryJob, isPending: isRetrying } = useRetryJob();
    const { mutateAsync: promoteJobs, isPending: isPromoting } =
        usePromoteJobs();
    const { mutateAsync: deleteJobs, isPending: isDeleting } = useDeleteJobs();
    const refetchJobQuery = useRefetchJobsinQueue();
    const jobsQuery = useGetJobsInQueues();

    const pauseQueueQuery = usePauseQueue();

    let allJobInSelectedState = $derived(
        queueState.jobCounts?.[queueState.currentStatus] ?? 0,
    );

    let hasSelection = $derived(queueState.active.selectedJobIds.length > 0);
    let hasFilters = $derived(queueState.searchFilters.length > 0);
    let hasJobsInState = $derived(allJobInSelectedState > 0);
    let toolbarElement = $state<HTMLElement | null>(null);

    useQueueShortcuts({
        tabId: () => queueState.tabId,
        toolbar: () => toolbarElement,
        hasSelection: () => hasSelection,
        hasJobsInState: () => hasJobsInState,
        canEdit: () => canEdit,
        onPromoteSelected: () => {
            if (canEdit && queueState.currentStatus === "delayed")
                void promoteJobs("selected");
        },
        onPromoteAll: () => {
            if (canEdit && queueState.currentStatus === "delayed")
                void promoteJobs("all");
        },
        onRetrySelected: () => {
            if (
                canEdit &&
                (queueState.currentStatus === "failed" ||
                    queueState.currentStatus === "completed")
            ) {
                void retryJob({
                    mode: "selected",
                    retryJobStatus: queueState.currentStatus,
                });
            }
        },
        onRetryAll: () => {
            if (
                canEdit &&
                (queueState.currentStatus === "failed" ||
                    queueState.currentStatus === "completed")
            ) {
                void retryJob({
                    mode: "all",
                    retryJobStatus: queueState.currentStatus,
                });
            }
        },
        onDeleteSelected: () => {
            if (canEdit && queueState.currentStatus !== "active")
                void deleteJobs("selected");
        },
        onDeleteAll: () => {
            if (canEdit && queueState.currentStatus !== "active")
                void deleteJobs("all");
        },
        onRefresh: () => void refetchJobQuery(),
        onPause: () => {
            if (
                canEdit &&
                queueDetailsQuery.data &&
                !pauseQueueQuery.isPending
            ) {
                void pauseQueueQuery.mutateAsync(
                    !queueDetailsQuery.data.isPaused,
                );
            }
        },
    });
</script>

<Scroll.ScrollArea class="space-y-4 bg-muted/10 p-1 flex justify-between">
    <div
        bind:this={toolbarElement}
        class="flex justify-between items-center h-(--queue-toolbar-height) min-w-[50vw]"
    >
        <!-- LEFT ACTIONS: ADD, PROMOTE, RETRY, DELETE -->
        <div class="flex gap-1">
            {#if canEdit}
                <JobForm />

                {#if queueState.currentStatus === "delayed"}
                    <JobActionButton
                        icon={ArrowBigUpDash}
                        isLoading={isPromoting}
                        isDisabled={!hasSelection}
                        isDropdownDisabled={!hasJobsInState}
                        onclick={() => promoteJobs("selected")}
                        title="Promote selected jobs"
                        shortcut={globalStore.shortcut("T")}
                    >
                        {#snippet menuContent()}
                            <DropdownMenu.Item
                                onclick={() => promoteJobs("selected")}
                                disabled={!hasSelection}
                            >
                                <ArrowBigUpDash class="mr-2 h-4" />
                                <span>Promote Selected</span>
                                <kbd
                                    class="ml-auto font-mono text-xs opacity-70"
                                >
                                    {globalStore.shortcut("T")}
                                </kbd>
                            </DropdownMenu.Item>
                            <DropdownMenu.Item
                                onclick={() => promoteJobs("filtered")}
                                disabled={!hasFilters || !hasJobsInState}
                            >
                                <Filter class="mr-2 h-4" />
                                <span>Promote Filtered</span>
                            </DropdownMenu.Item>
                            <DropdownMenu.Separator />
                            <DropdownMenu.Item
                                onclick={() => promoteJobs("all")}
                                disabled={!hasJobsInState}
                            >
                                <Asterisk class="mr-2 h-4" />
                                <span>Promote All</span>
                                <kbd
                                    class="ml-auto font-mono text-xs opacity-70"
                                >
                                    {globalStore.shortcut("T", true, true)}
                                </kbd>
                            </DropdownMenu.Item>
                        {/snippet}
                    </JobActionButton>
                {/if}

                {#if queueState.currentStatus === "failed" || queueState.currentStatus === "completed"}
                    <JobActionButton
                        icon={RotateCcw}
                        isLoading={isRetrying}
                        isDisabled={!hasSelection}
                        isDropdownDisabled={!hasJobsInState}
                        onclick={() =>
                            retryJob({
                                mode: "selected",
                                retryJobStatus: queueState.currentStatus,
                            })}
                        title="Retry selected jobs"
                        shortcut={globalStore.shortcut("Z")}
                    >
                        {#snippet menuContent()}
                            <DropdownMenu.Item
                                onclick={() =>
                                    retryJob({
                                        mode: "selected",
                                        retryJobStatus:
                                            queueState.currentStatus,
                                    })}
                                class="flex justify-between items-center"
                                disabled={!hasSelection}
                            >
                                <div class="flex items-center gap-2">
                                    <RotateCcw class="h-4" />
                                    <span>Retry Selected</span>
                                </div>
                                <kbd class="text-xs opacity-70">
                                    {globalStore.shortcut("Z")}
                                </kbd>
                            </DropdownMenu.Item>

                            <DropdownMenu.Item
                                onclick={() =>
                                    retryJob({
                                        mode: "filtered",
                                        retryJobStatus:
                                            queueState.currentStatus,
                                    })}
                                disabled={!hasFilters || !hasJobsInState}
                                class="flex items-center gap-2"
                            >
                                <Filter class="h-4" />
                                <span>Retry Filtered</span>
                            </DropdownMenu.Item>

                            <DropdownMenu.Separator />

                            <DropdownMenu.Item
                                onclick={() =>
                                    retryJob({
                                        mode: "all",
                                        retryJobStatus:
                                            queueState.currentStatus,
                                    })}
                                disabled={!hasJobsInState}
                                class="flex justify-between items-center"
                            >
                                <div class="flex items-center gap-2">
                                    <Asterisk
                                        class="mr-2 h-4 w-4 fill-orange-500/20"
                                    />
                                    <span class="font-medium">Retry All</span>
                                </div>
                                <kbd class="text-xs opacity-70">
                                    {globalStore.shortcut("Z", true)}
                                </kbd>
                            </DropdownMenu.Item>
                        {/snippet}
                    </JobActionButton>
                {/if}

                {#if queueState.currentStatus !== "active"}
                    <JobActionButton
                        icon={Trash2}
                        isLoading={isDeleting}
                        isDisabled={!hasSelection}
                        isDropdownDisabled={!hasJobsInState}
                        onclick={() => deleteJobs("selected")}
                        title="Delete selected jobs"
                        shortcut={"Del"}
                        class="text-red-500 hover:text-red-600"
                    >
                        {#snippet menuContent()}
                            <DropdownMenu.Item
                                onclick={() => deleteJobs("selected")}
                                disabled={!hasSelection}
                            >
                                <Trash2 class="h-4 w-4 text-red-500" />
                                <span>
                                    Delete Selected ({queueState.active
                                        .selectedJobIds.length})
                                </span>
                                <kbd class="text-xs opacity-70">{"Del"}</kbd>
                            </DropdownMenu.Item>
                            <DropdownMenu.Item
                                onclick={() => deleteJobs("filtered")}
                                disabled={!hasFilters || !hasJobsInState}
                            >
                                <Filter class="h-4 w-4 text-red-500" />
                                <span>Delete Filtered</span>
                            </DropdownMenu.Item>
                            <DropdownMenu.Separator />
                            <DropdownMenu.Item
                                onclick={() => deleteJobs("all")}
                                class="flex justify-between"
                            >
                                <Shredder class="text-red-500 h-4 w-4" />
                                <span>
                                    Delete All ({allJobInSelectedState})
                                </span>
                                <kbd
                                    class="ml-auto font-mono text-xs opacity-70"
                                >
                                    {"Shift + Del"}
                                </kbd>
                            </DropdownMenu.Item>
                        {/snippet}
                    </JobActionButton>
                {/if}
            {/if}
            <JobExportData />
        </div>

        <!-- RIGHT ACTIONS: SEARCH & FILTER -->
        <div class="flex gap-1 ps-2">
            <QueueWorkersDialog />
            <QueueMetricsDialog />
            <JobSearch />
            <ButtonGroup.Root class="gap-1">
                <Tooltip>
                    <TooltipTrigger>
                        <Button
                            variant="ghost"
                            class={cn(
                                "py-2 px-3! cursor-pointer rounded-sm",
                                "bg-accent hover:text-primary shadow border hover:bg-card!",
                            )}
                            disabled={jobsQuery.isFetching}
                            onclick={refetchJobQuery}
                        >
                            <RefreshCcw class={cn("h-4 w-4")} />
                        </Button>
                    </TooltipTrigger>
                    <TooltipContent>
                        Refresh
                        <kbd
                            class="ml-2 rounded border border-border/50 px-1.5 py-0.5 font-mono text-[10px]"
                        >
                            {globalStore.shortcut("R", true)}
                        </kbd>
                    </TooltipContent>
                </Tooltip>
                {#if canEdit}
                    <Tooltip>
                        <TooltipTrigger>
                            <Button
                                variant="ghost"
                                class={cn(
                                    " py-2 px-3! cursor-pointer rounded-sm",
                                    "bg-accent hover:text-primary shadow border hover:bg-card!",
                                )}
                                size="default"
                                disabled={queueDetailsQuery.isFetching ||
                                    pauseQueueQuery.isPending}
                                onclick={() =>
                                    queueDetailsQuery.data &&
                                    pauseQueueQuery.mutateAsync(
                                        !queueDetailsQuery.data.isPaused,
                                    )}
                            >
                                {#if pauseQueueQuery.isPending}
                                    <Spinner />
                                {:else if queueDetailsQuery.data?.isPaused}
                                    <Play fill="currentColor" />
                                {:else}
                                    <Pause fill="currentColor" />
                                {/if}
                            </Button>
                        </TooltipTrigger>
                        <TooltipContent>
                            Pause/Resume Queue Globally
                            <kbd
                                class="ml-2 rounded border border-border/50 px-1.5 py-0.5 font-mono text-[10px]"
                            >
                                Ctrl + U
                            </kbd>
                        </TooltipContent>
                    </Tooltip>
                    <ObliterateQueueDialog />
                {/if}
            </ButtonGroup.Root>
        </div>
    </div>
    <Scroll.Scrollbar orientation="horizontal" />
</Scroll.ScrollArea>
