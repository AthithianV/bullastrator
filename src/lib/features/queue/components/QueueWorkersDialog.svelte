<script lang="ts">
    import * as Dialog from "ui/dialog";
    import { RefreshCcw, Server } from "@lucide/svelte";
    import InfiniteScanLoader from "shared/components/loaders/InfiniteScanLoader.svelte";
    import Badge from "$lib/shared/components/ui/badge/badge.svelte";
    import { Button } from "shared/components/ui/button";
    import Tooltip from "shared/components/ui/tooltip/tooltip.svelte";
    import TooltipTrigger from "shared/components/ui/tooltip/tooltip-trigger.svelte";
    import TooltipContent from "shared/components/ui/tooltip/tooltip-content.svelte";
    import { cn } from "tailwind-variants";
    import {
        useGetQueueWorkers,
        useGetQueuesDetails,
    } from "queue/hooks/queue.hooks";
    import { useQueueState } from "queue/store/queueContext.svelte";

    let open = $state(false);
    const queueState = useQueueState();
    const queueDetailsQuery = useGetQueuesDetails();
    const workersQuery = useGetQueueWorkers(() => open);

    const workers = $derived(workersQuery.data ?? []);
    const badgeCount = $derived(
        open ? workers.length : (queueDetailsQuery.data?.activeWorkers ?? 0),
    );

    function formatDuration(totalSeconds: number) {
        const secs = Math.max(0, Math.floor(totalSeconds));
        if (secs < 60) return `${secs}s`;
        const minutes = Math.floor(secs / 60);
        const remSecs = secs % 60;
        if (minutes < 60)
            return remSecs > 0 ? `${minutes}m ${remSecs}s` : `${minutes}m`;
        const hours = Math.floor(minutes / 60);
        const remMins = minutes % 60;
        if (hours < 24)
            return remMins > 0 ? `${hours}h ${remMins}m` : `${hours}h`;
        const days = Math.floor(hours / 24);
        const remHours = hours % 24;
        return remHours > 0 ? `${days}d ${remHours}h` : `${days}d`;
    }
</script>

<Dialog.Root bind:open>
    <Tooltip>
        <TooltipTrigger>
            {#snippet child({ props })}
                <Dialog.Trigger
                    {...props}
                    class={cn(
                        "inline-flex items-center justify-center gap-1.5 py-2 px-3! cursor-pointer rounded-sm text-sm font-medium",
                        "bg-accent hover:text-primary shadow border hover:bg-card!",
                    )}
                    aria-label="Active Workers"
                >
                    <Server class="h-4 w-4" />

                    {#if badgeCount > 0}
                        <Badge
                            class="group relative h-5 min-w-5 overflow-hidden rounded-full px-0 font-mono tabular-nums transition-all"
                        >
                            <span class="inline-flex items-center">
                                {badgeCount}
                            </span>
                        </Badge>
                    {/if}
                </Dialog.Trigger>
            {/snippet}
        </TooltipTrigger>
        <TooltipContent>Active Workers ({badgeCount})</TooltipContent>
    </Tooltip>

    <Dialog.Content
        class="bg-card! w-[56vw] max-w-[56vw] sm:max-w-[56vw] border-none p-3 gap-2"
    >
        <div
            class="flex flex-wrap items-center justify-between gap-2 px-3 pt-2 pb-1 pr-9"
        >
            <h3 class="font-semibold text-lg flex items-center gap-2">
                <span>Workers - ({queueState.queueName})</span>
                <Badge variant="secondary">{workers.length}</Badge>
            </h3>
            <Button
                size="sm"
                variant="outline"
                class="h-7 px-2.5 text-xs"
                disabled={workersQuery.isFetching}
                onclick={() => void workersQuery.refetch()}
            >
                <RefreshCcw
                    class={cn(
                        "h-3.5 w-3.5",
                        workersQuery.isFetching && "animate-spin",
                    )}
                />
                Refresh
            </Button>
        </div>

        <div
            class="relative max-h-[55vh] min-h-[40vh] overflow-auto rounded-sm border border-border/50 bg-background"
        >
            <InfiniteScanLoader loading={workersQuery.isFetching} />

            {#if workersQuery.isError}
                <div class="p-4 text-sm text-destructive">
                    {workersQuery.error?.message || "Failed to load workers"}
                </div>
            {:else if !workersQuery.isLoading && workers.length === 0}
                <div class="p-6 text-center space-y-1">
                    <p class="text-sm text-muted-foreground">
                        No active workers found for this queue.
                    </p>
                    <p class="text-xs text-muted-foreground/70">
                        Only workers connected to this Redis node using BullMQ's
                        default client name format appear here.
                    </p>
                </div>
            {:else if workers.length > 0}
                <table class="w-full text-left text-sm">
                    <thead
                        class="sticky top-0 bg-muted/60 backdrop-blur-sm border-b border-border/50 text-xs uppercase tracking-wide text-muted-foreground"
                    >
                        <tr>
                            <th class="px-4 py-2.5 font-medium">Address</th>
                            <th class="px-4 py-2.5 font-medium">Name</th>
                            <th class="px-4 py-2.5 font-medium">Active For</th>
                            <th class="px-4 py-2.5 font-medium">Idle</th>
                            <th class="px-4 py-2.5 font-medium">Last Cmd</th>
                            <th class="px-4 py-2.5 font-medium">Client ID</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-border/30 font-mono">
                        {#each workers as worker (worker.id)}
                            <tr class="hover:bg-muted/30">
                                <td class="px-4 py-2.5 text-foreground">
                                    {worker.addr || worker.ip || "-"}
                                </td>
                                <td
                                    class="px-4 py-2.5 text-muted-foreground font-sans"
                                >
                                    {worker.workerName || "—"}
                                </td>
                                <td class="px-4 py-2.5 text-foreground">
                                    {formatDuration(worker.ageSecs)}
                                </td>
                                <td class="px-4 py-2.5 text-muted-foreground">
                                    {formatDuration(worker.idleSecs)}
                                </td>
                                <td class="px-4 py-2.5 text-muted-foreground">
                                    {worker.cmd || "—"}
                                </td>
                                <td class="px-4 py-2.5 text-muted-foreground">
                                    {worker.id || "—"}
                                </td>
                            </tr>
                        {/each}
                    </tbody>
                </table>
            {:else}
                <div class="p-6 text-center text-xs text-muted-foreground">
                    Loading workers...
                </div>
            {/if}
        </div>

        <div
            class="flex items-center justify-between px-3 pt-1 text-xs text-muted-foreground"
        >
            <span>Auto-refreshes every 5s while open.</span>
            <span>
                {workers.length}
                {workers.length === 1 ? "worker" : "workers"} connected
            </span>
        </div>
    </Dialog.Content>
</Dialog.Root>
