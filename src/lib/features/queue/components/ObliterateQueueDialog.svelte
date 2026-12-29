<script lang="ts">
    import * as Dialog from "ui/dialog";
    import { AlertTriangle, Shredder } from "@lucide/svelte";
    import { Button } from "shared/components/ui/button";
    import { Input } from "shared/components/ui/input";
    import { Label } from "shared/components/ui/label";
    import { Checkbox } from "shared/components/ui/checkbox";
    import Spinner from "shared/components/ui/spinner/spinner.svelte";
    import Tooltip from "shared/components/ui/tooltip/tooltip.svelte";
    import TooltipTrigger from "shared/components/ui/tooltip/tooltip-trigger.svelte";
    import TooltipContent from "shared/components/ui/tooltip/tooltip-content.svelte";
    import { cn } from "tailwind-variants";
    import { useObliterateQueue } from "queue/hooks/queue.hooks";
    import { useQueueState } from "queue/store/queueContext.svelte";

    const queueState = useQueueState();
    const obliterateMutation = useObliterateQueue();

    let open = $state(false);
    let confirmName = $state("");
    let force = $state(false);

    const canConfirm = $derived(
        confirmName.trim() === queueState.queueName &&
            !obliterateMutation.isPending,
    );

    function handleOpenChange(nextOpen: boolean) {
        open = nextOpen;
        if (!nextOpen) {
            confirmName = "";
            force = false;
        }
    }

    async function handleObliterate(event: SubmitEvent) {
        event.preventDefault();
        if (!canConfirm) return;
        try {
            await obliterateMutation.mutateAsync(force);
            handleOpenChange(false);
        } catch {
            // Error toast is handled by invokeWrapper.
        }
    }
</script>

<Dialog.Root {open} onOpenChange={handleOpenChange}>
    <Tooltip>
        <TooltipTrigger>
            <Dialog.Trigger>
                {#snippet child({ props })}
                    <Button
                        {...props}
                        variant="ghost"
                        size="default"
                        aria-label="Obliterate queue"
                        class={cn(
                            "py-2 px-3! cursor-pointer rounded-sm",
                            "bg-accent text-red-500 hover:text-red-600 shadow border hover:bg-card!",
                        )}
                        disabled={obliterateMutation.isPending}
                    >
                        {#if obliterateMutation.isPending}
                            <Spinner />
                        {:else}
                            <Shredder class="h-4 w-4" />
                        {/if}
                    </Button>
                {/snippet}
            </Dialog.Trigger>
        </TooltipTrigger>
        <TooltipContent>Obliterate Queue</TooltipContent>
    </Tooltip>

    <Dialog.Content class="sm:max-w-md">
        <Dialog.Header>
            <Dialog.Title class="flex items-center gap-2 text-red-500">
                <AlertTriangle class="h-5 w-5" />
                <span>Obliterate Queue</span>
            </Dialog.Title>
            <Dialog.Description>
                This permanently destroys
                <strong class="font-mono text-foreground">
                    {queueState.queueName}
                </strong>
                and all of its jobs, logs, metrics, and metadata in Redis. This action
                cannot be undone.
            </Dialog.Description>
        </Dialog.Header>

        <form class="space-y-4 pt-2" onsubmit={handleObliterate}>
            <div class="space-y-2">
                <Label for="obliterate-confirm-input">
                    Type
                    <code
                        class="rounded bg-muted px-1.5 py-0.5 font-mono text-xs"
                    >
                        {queueState.queueName}
                    </code>
                    to confirm
                </Label>
                <Input
                    id="obliterate-confirm-input"
                    bind:value={confirmName}
                    placeholder={queueState.queueName}
                    autocomplete="off"
                    spellcheck={false}
                />
            </div>

            <div
                class="flex items-start gap-2.5 rounded-md border border-border/60 bg-muted/30 p-3"
            >
                <Checkbox
                    id="obliterate-force-checkbox"
                    bind:checked={force}
                    class="mt-0.5"
                />
                <div class="space-y-0.5 leading-snug">
                    <Label
                        for="obliterate-force-checkbox"
                        class="cursor-pointer text-sm font-medium"
                    >
                        Force obliterate
                    </Label>
                    <p class="text-xs text-muted-foreground">
                        Also remove currently active jobs and locks.
                    </p>
                </div>
            </div>

            <Dialog.Footer>
                <Button
                    type="button"
                    variant="outline"
                    onclick={() => handleOpenChange(false)}
                    disabled={obliterateMutation.isPending}
                >
                    Cancel
                </Button>
                <Button
                    type="submit"
                    variant="destructive"
                    disabled={!canConfirm}
                >
                    {#if obliterateMutation.isPending}
                        <Spinner class="mr-2" />
                    {/if}
                    Obliterate Queue
                </Button>
            </Dialog.Footer>
        </form>
    </Dialog.Content>
</Dialog.Root>
