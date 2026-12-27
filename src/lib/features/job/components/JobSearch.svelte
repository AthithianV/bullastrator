<script lang="ts">
    import { Equal, EqualNot, Search, Square, X } from "@lucide/svelte";
    import TooltipContent from "components/ui/tooltip/tooltip-content.svelte";
    import TooltipTrigger from "components/ui/tooltip/tooltip-trigger.svelte";
    import Tooltip from "components/ui/tooltip/tooltip.svelte";
    import {
        useAbortJobsFetch,
        useGetJobsInQueues,
    } from "job/hooks/job.hooks.svelte";
    import type {
        JobFilterType,
        TimeOperator,
    } from "job/interface/jobPayload.types";
    import { filterJobSchema } from "job/schema/jobFilter.schema";
    import {
        CircleAlert,
        Clock,
        Funnel,
        Hash,
        ListFilter,
        Type,
    } from "lucide-svelte";
    import { useQueueState } from "queue/store/queueContext.svelte";
    import { Badge } from "shared/components/ui/badge";
    import Button from "shared/components/ui/button/button.svelte";
    import { Card } from "shared/components/ui/card";
    import Separator from "shared/components/ui/separator/separator.svelte";
    import { globalStore } from "shared/stores/global.svelte";
    import { cn } from "shared/utils";
    import { defaults, superForm } from "sveltekit-superforms";
    import { zod4 } from "sveltekit-superforms/adapters";
    import { Input } from "ui/input";
    import * as Popover from "ui/popover";
    import SubmitShortcut from "shared/components/form/SubmitShortcut.svelte";
    import { submitOnModEnter } from "shared/helpers/formShortcuts";

    const LIMIT_OPTIONS = [25, 50, 100, 250] as const;

    type TextFilterId = "jobId" | "keyword" | "failedReason";
    type NegateKey = "jobIdNegate" | "keywordNegate" | "failedReasonNegate";

    const textFilters: {
        id: TextFilterId;
        negateKey: NegateKey;
        label: string;
        icon: any;
        placeholder: string;
    }[] = [
        {
            id: "jobId",
            negateKey: "jobIdNegate",
            label: "Job ID",
            icon: Hash,
            placeholder: "e.g. 10255",
        },
        {
            id: "keyword",
            negateKey: "keywordNegate",
            label: "Keyword Data",
            icon: Type,
            placeholder: "Search JSON content...",
        },
        {
            id: "failedReason",
            negateKey: "failedReasonNegate",
            label: "Failed Reason",
            icon: CircleAlert,
            placeholder: "Error message...",
        },
    ];

    function toLocalDateTimeInput(timestampMs: number): string {
        const date = new Date(timestampMs);
        if (Number.isNaN(date.getTime())) return "";
        const pad = (n: number) => String(n).padStart(2, "0");
        return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
    }

    function fromLocalDateTimeInput(value: string): number | null {
        if (!value.trim()) return null;
        const ts = new Date(value).getTime();
        return Number.isFinite(ts) ? ts : null;
    }

    const queueJobsQuery = useGetJobsInQueues();
    const abortRefetch = useAbortJobsFetch();

    let open = $state(false);
    let activeType = $state<string>("jobId");

    let queueState = useQueueState();

    let scannedCount = $derived(
        Math.min(
            queueJobsQuery.data?.pages[queueJobsQuery.data?.pages.length - 1]
                .nextCursor ?? 0,
            queueState.jobCounts[queueState.currentStatus],
        ),
    );

    const totalJobsFetched = $derived(
        queueJobsQuery.data?.pages.reduce(
            (acc, page) => acc + page.jobs.length,
            0,
        ) ?? 0,
    );

    // Initialize SuperForm
    const initialData = defaults(zod4(filterJobSchema));

    const { form, errors, enhance, submit } = superForm(initialData, {
        id: `filter-jobs-${queueState.connectionId}-${queueState.queueName}-${queueState.currentStatus}`,
        validators: zod4(filterJobSchema),
        SPA: true, // Client-side validation only
        dataType: "json",
        resetForm: false,
        onUpdate({ form: f }) {
            if (f.valid) {
                const formData = f.data;
                const nextFilters: JobFilterType[] = [];

                if (formData.jobId) {
                    nextFilters.push({
                        type: "JobId",
                        value: formData.jobId,
                        negate: Boolean(formData.jobIdNegate),
                    });
                }
                if (formData.keyword) {
                    nextFilters.push({
                        type: "Keyword",
                        value: formData.keyword,
                        negate: Boolean(formData.keywordNegate),
                    });
                }
                if (formData.failedReason) {
                    nextFilters.push({
                        type: "FailedReason",
                        value: formData.failedReason,
                        negate: Boolean(formData.failedReasonNegate),
                    });
                }
                if (formData.timestamp) {
                    const parsedTs = fromLocalDateTimeInput(formData.timestamp);
                    if (parsedTs !== null) {
                        nextFilters.push({
                            type: "Timestamp",
                            value: parsedTs,
                            operator: (formData.timestampOp ??
                                "gte") as TimeOperator,
                        });
                    }
                }

                queueState.searchFilters = nextFilters;
                queueState.itemsPerPage = LIMIT_OPTIONS.includes(
                    formData.limit as (typeof LIMIT_OPTIONS)[number],
                )
                    ? formData.limit
                    : 50;
                queueState.active.selectedJobIds = [];
                queueState.active.selectedJob = null;
                queueState.active.jobViewSize = 0;
                queueState.searchCursor = 0;
                queueState.searchLimit = queueState.itemsPerPage;

                open = false;
            } else {
                console.log("Validation Errors:", f.errors);
            }
        },
    });

    function clearFilters(e: MouseEvent) {
        e.stopPropagation(); // Prevent the popover from opening
        queueState.searchFilters = [];
        $form = defaults(zod4(filterJobSchema)).data; // Reset form values
        handleApply(); // Trigger a fresh fetch
    }

    $effect(() => {
        const defaultState = defaults(zod4(filterJobSchema));
        const nextFormData = defaultState.data;
        nextFormData.limit = LIMIT_OPTIONS.includes(
            queueState.itemsPerPage as (typeof LIMIT_OPTIONS)[number],
        )
            ? queueState.itemsPerPage
            : 50;

        if (queueState.searchFilters && queueState.searchFilters.length > 0) {
            for (const f of queueState.searchFilters) {
                switch (f.type) {
                    case "JobId":
                        nextFormData.jobId = f.value;
                        nextFormData.jobIdNegate = Boolean(f.negate);
                        break;
                    case "Keyword":
                        nextFormData.keyword = f.value;
                        nextFormData.keywordNegate = Boolean(f.negate);
                        break;
                    case "FailedReason":
                        nextFormData.failedReason = f.value;
                        nextFormData.failedReasonNegate = Boolean(f.negate);
                        break;
                    case "Timestamp":
                        nextFormData.timestamp = toLocalDateTimeInput(f.value);
                        nextFormData.timestampOp =
                            f.operator === "lte" ? "lte" : "gte";
                        break;
                }
            }
        }

        $form = nextFormData;
    });

    function handleApply() {
        submit();
    }

    function activate(id: string) {
        activeType = id;
    }

    function toggleNegate(negateKey: NegateKey) {
        $form[negateKey] = !$form[negateKey];
    }

    function toggleTimeOperator() {
        $form.timestampOp = $form.timestampOp === "lte" ? "gte" : "lte";
    }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form use:enhance class="flex gap-2" onkeydown={submitOnModEnter}>
    <Card
        class="flex flex-row items-center py-1 px-2 gap-2 shadow pb-0 bg-accent border rounded-[5px]"
    >
        <Button
            variant="ghost"
            class="h-2 p-0 w-2 text-red-500 hover:text-red-600 cursor-pointer z-10 mb-0.5"
            onclick={() => {
                abortRefetch();
            }}
            disabled={!queueJobsQuery.isFetching}
        >
            <Square class="h-1 w-1" fill={"currentColor"} />
        </Button>
        <Separator orientation="vertical" />

        <span class="text-xs font-mono text-blue-400 text-nowrap flex-nowrap">
            {scannedCount} / {queueState.jobCounts[queueState.currentStatus]}
        </span>

        {#if queueState.searchFilters.length > 0}
            <Separator orientation="vertical" />
            <div class="flex flex-nowrap items-center gap-2">
                <span class="text-xs uppercase text-gray-400 font-bold">
                    Matched:
                </span>
                <span class="text-xs font-mono text-blue-400">
                    {totalJobsFetched}
                </span>
            </div>
        {/if}

        {#if queueState.active.selectedJobIds.length > 0}
            <Separator orientation="vertical" />
            <span
                class="text-xs font-mono bg-primary rounded px-2 py-1 text-black mb-1 font-bold"
            >
                {queueState.active.selectedJobIds.length}
            </span>
        {/if}
    </Card>
    <div
        class="flex items-center bg-accent shadow px-2 rounded-[5px] max-lg:hidden border"
    >
        <Search class="h-4 w-4" />
        <Input
            data-queue-shortcut="search"
            bind:value={$form.keyword}
            class="bg-transparent dark:bg-transparent border-none shadow-none w-80 py-0"
            placeholder="Search Keyword [{globalStore.shortcut('F')}]"
            type="text"
            onkeydown={(e) => e.key === "Enter" && handleApply()}
        />
    </div>

    <Popover.Root bind:open>
        <Popover.Trigger>
            {#snippet child({ props })}
                <Tooltip>
                    <TooltipTrigger>
                        {#snippet child({ props: tooltipProps })}
                            <Button
                                data-queue-shortcut="filter"
                                variant="ghost"
                                {...tooltipProps}
                                {...props}
                                class="gap-2 border py-1 hover:bg-card!"
                            >
                                <Funnel class="h-4 w-4" />
                                {#if queueState.searchFilters.length > 0}
                                    <Badge
                                        class="group relative h-5 min-w-5 overflow-hidden rounded-full px-0 font-mono tabular-nums transition-all hover:bg-red-500"
                                        onclick={clearFilters}
                                    >
                                        <span
                                            class="inline-flex items-center group-hover:hidden"
                                        >
                                            {queueState.searchFilters.length}
                                        </span>

                                        <span
                                            class="hidden items-center group-hover:inline-flex"
                                        >
                                            <X class="h-1 w-1" />
                                        </span>
                                    </Badge>
                                {/if}
                            </Button>
                        {/snippet}
                    </TooltipTrigger>
                    <TooltipContent>
                        Advanced Search
                        <kbd
                            class="ml-2 rounded border border-border/50 px-1.5 py-0.5 font-mono text-[10px]"
                        >
                            {globalStore.shortcut("F", true)}
                        </kbd>
                    </TooltipContent>
                </Tooltip>
            {/snippet}
        </Popover.Trigger>

        <Popover.Content class="w-150 max-w-[95vw] p-0" align="end">
            <div class="px-4 py-3 bg-muted/40 border-b">
                <h4 class="font-medium text-sm">Filter Jobs</h4>
                <p class="text-xs text-muted-foreground">
                    Click the operator button to toggle matching mode.
                </p>
            </div>

            <div class="max-h-100 overflow-y-auto">
                <table class="w-full text-sm">
                    <thead
                        class="text-xs text-muted-foreground bg-muted/20 text-left"
                    >
                        <tr>
                            <th class="px-4 py-2 font-medium w-40">Category</th>
                            <th class="px-4 py-2 font-medium">Value</th>
                        </tr>
                    </thead>
                    <tbody>
                        {#each textFilters as filter}
                            {@const isActive = activeType === filter.id}
                            {@const isNegated = Boolean(
                                $form[filter.negateKey],
                            )}
                            {@const errorKey =
                                filter.id as keyof typeof $errors}

                            <tr
                                class={cn(
                                    "border-b transition-colors cursor-pointer",
                                    isActive
                                        ? "bg-blue-50/50 dark:bg-blue-900/10"
                                        : "hover:bg-muted/50",
                                )}
                                onclick={() => activate(filter.id)}
                            >
                                <td class="px-4 py-3 align-middle">
                                    <div
                                        class="flex items-center gap-2 text-foreground"
                                    >
                                        <filter.icon
                                            class="h-3.5 w-3.5 opacity-70"
                                        />
                                        <span>{filter.label}</span>
                                    </div>
                                </td>

                                <td class="px-4 py-2">
                                    <div class="flex flex-col gap-1">
                                        <div class="flex items-center gap-1.5">
                                            <Button
                                                type="button"
                                                variant="outline"
                                                size="sm"
                                                class={cn(
                                                    "h-8 w-10 shrink-0 px-0 bg-background! hover:bg-muted cursor-pointer",
                                                    isNegated
                                                        ? "border-amber-500/50 text-amber-500 hover:text-amber-500"
                                                        : "text-foreground",
                                                )}
                                                title={isNegated
                                                    ? "Not equal / does not include (click to switch to =)"
                                                    : "Equal / includes (click to switch to !=)"}
                                                aria-label={`Toggle operator for ${filter.label}`}
                                                aria-pressed={isNegated}
                                                onclick={(e) => {
                                                    e.stopPropagation();
                                                    toggleNegate(
                                                        filter.negateKey,
                                                    );
                                                }}
                                            >
                                                {#if isNegated}
                                                    <EqualNot
                                                        class="h-3.5 w-3.5"
                                                    />
                                                {:else}
                                                    <Equal
                                                        class="h-3.5 w-3.5"
                                                    />
                                                {/if}
                                            </Button>

                                            <Input
                                                type="text"
                                                class={cn(
                                                    "h-8 bg-background flex-1",
                                                    $errors[errorKey] &&
                                                        "border-destructive focus-visible:ring-destructive",
                                                )}
                                                placeholder={isNegated
                                                    ? `Exclude: ${filter.placeholder}`
                                                    : filter.placeholder}
                                                bind:value={$form[filter.id]}
                                                onfocus={() =>
                                                    activate(filter.id)}
                                                onkeydown={(e) =>
                                                    e.key === "Enter" &&
                                                    handleApply()}
                                            />

                                            {#if $form[filter.id]}
                                                <Button
                                                    type="button"
                                                    variant="ghost"
                                                    size="icon"
                                                    class="h-8 w-8 shrink-0 text-muted-foreground hover:text-foreground cursor-pointer"
                                                    aria-label={`Clear ${filter.label} filter`}
                                                    onclick={(e) => {
                                                        e.stopPropagation();
                                                        $form[filter.id] = "";
                                                    }}
                                                >
                                                    <X class="h-3.5 w-3.5" />
                                                </Button>
                                            {/if}
                                        </div>
                                        {#if $errors[errorKey]}
                                            <span
                                                class="text-[10px] text-destructive font-medium"
                                            >
                                                {$errors[errorKey]}
                                            </span>
                                        {/if}
                                    </div>
                                </td>
                            </tr>
                        {/each}

                        <!-- Time filter row -->
                        <tr
                            class={cn(
                                "border-b last:border-0 transition-colors cursor-pointer",
                                activeType === "timestamp"
                                    ? "bg-blue-50/50 dark:bg-blue-900/10"
                                    : "hover:bg-muted/50",
                            )}
                            onclick={() => activate("timestamp")}
                        >
                            <td class="px-4 py-3 align-middle">
                                <div
                                    class="flex items-center gap-2 text-foreground"
                                >
                                    <Clock class="h-3.5 w-3.5 opacity-70" />
                                    <span>Time</span>
                                </div>
                            </td>

                            <td class="px-4 py-2">
                                <div class="flex flex-col gap-1">
                                    <div class="flex items-center gap-1.5">
                                        <Button
                                            type="button"
                                            variant="outline"
                                            size="sm"
                                            class="h-8 w-10 shrink-0 px-0 bg-background! text-primary hover:bg-primary/20 hover:text-primary cursor-pointer"
                                            title={$form.timestampOp === "lte"
                                                ? "Less than or equal (click to switch to >=)"
                                                : "Greater than or equal (click to switch to <=)"}
                                            aria-label="Toggle time comparison operator"
                                            onclick={(e) => {
                                                e.stopPropagation();
                                                toggleTimeOperator();
                                            }}
                                        >
                                            {#if $form.timestampOp === "lte"}
                                                <svg
                                                    class="h-3.5 w-3.5"
                                                    viewBox="0 0 24 24"
                                                    fill="none"
                                                    stroke="currentColor"
                                                    stroke-width="2"
                                                    stroke-linecap="round"
                                                    stroke-linejoin="round"
                                                    aria-hidden="true"
                                                >
                                                    <path d="m18 5-12 5 12 5" />
                                                    <path d="M6 19h12" />
                                                </svg>
                                            {:else}
                                                <svg
                                                    class="h-3.5 w-3.5"
                                                    viewBox="0 0 24 24"
                                                    fill="none"
                                                    stroke="currentColor"
                                                    stroke-width="2"
                                                    stroke-linecap="round"
                                                    stroke-linejoin="round"
                                                    aria-hidden="true"
                                                >
                                                    <path d="m6 5 12 5-12 5" />
                                                    <path d="M6 19h12" />
                                                </svg>
                                            {/if}
                                        </Button>

                                        <Input
                                            type="datetime-local"
                                            step="1"
                                            class={cn(
                                                "h-8 bg-background flex-1 font-mono text-xs",
                                                $errors.timestamp &&
                                                    "border-destructive focus-visible:ring-destructive",
                                            )}
                                            bind:value={$form.timestamp}
                                            onfocus={() =>
                                                activate("timestamp")}
                                            onkeydown={(e) =>
                                                e.key === "Enter" &&
                                                handleApply()}
                                        />

                                        {#if $form.timestamp}
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="icon"
                                                class="h-8 w-8 shrink-0 text-muted-foreground hover:text-foreground cursor-pointer"
                                                aria-label="Clear time filter"
                                                onclick={(e) => {
                                                    e.stopPropagation();
                                                    $form.timestamp = "";
                                                }}
                                            >
                                                <X class="h-3.5 w-3.5" />
                                            </Button>
                                        {/if}
                                    </div>
                                    {#if $errors.timestamp}
                                        <span
                                            class="text-[10px] text-destructive font-medium"
                                        >
                                            {$errors.timestamp}
                                        </span>
                                    {/if}
                                </div>
                            </td>
                        </tr>

                        <!-- Match / Page Limit row -->
                        <tr
                            class={cn(
                                "border-b last:border-0 transition-colors cursor-pointer",
                                activeType === "limit"
                                    ? "bg-blue-50/50 dark:bg-blue-900/10"
                                    : "hover:bg-muted/50",
                            )}
                            onclick={() => activate("limit")}
                        >
                            <td class="px-4 py-3 align-middle">
                                <div
                                    class="flex items-center gap-2 text-foreground"
                                >
                                    <ListFilter
                                        class="h-3.5 w-3.5 opacity-70"
                                    />
                                    <span>Limit</span>
                                </div>
                            </td>

                            <td class="px-4 py-2">
                                <div class="flex items-center gap-1.5">
                                    {#each LIMIT_OPTIONS as option}
                                        {@const isSelected =
                                            $form.limit === option}
                                        <Button
                                            type="button"
                                            variant="outline"
                                            size="sm"
                                            class={cn(
                                                "h-8 flex-1 font-mono text-xs  cursor-pointer",
                                                isSelected
                                                    ? "border-primary/70 text-primary font-semibold bg-background!"
                                                    : "text-muted-foreground hover:text-foreground",
                                            )}
                                            aria-pressed={isSelected}
                                            onclick={(e) => {
                                                e.stopPropagation();
                                                $form.limit = option;
                                            }}
                                        >
                                            {option}
                                        </Button>
                                    {/each}
                                </div>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <div class="p-3 border-t bg-muted/20 flex justify-end gap-2">
                <Button
                    variant="ghost"
                    size="sm"
                    onclick={() => (open = false)}
                >
                    Cancel
                </Button>
                <Button size="sm" onclick={handleApply}>
                    Apply Filter
                    <SubmitShortcut />
                </Button>
            </div>
        </Popover.Content>
    </Popover.Root>
</form>
