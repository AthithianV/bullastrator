<script lang="ts">
    import * as ButtonGroup from "ui/button-group";
    import Button from "ui/button/button.svelte";

    import { SquarePen } from "@lucide/svelte";
    import { useUpdateJobData } from "../hooks/job.hooks.svelte";

    import DataEditor from "components/editor/Editor.svelte";
    import { useQueueState } from "queue/store/queueContext.svelte";

    const { jobData, canEdit = true }: { jobData: string; canEdit?: boolean } =
        $props();

    const { mutateAsync: updateJobData } = useUpdateJobData();

    const queueState = useQueueState();

    let newJobData = $derived(jobData);

    let isJobDataChanges = $derived(jobData !== newJobData);

    const updateData = async () => {
        if (!canEdit || newJobData === jobData) return;

        if (
            jobData &&
            queueState.active.selectedJob &&
            queueState.currentStatus !== "active"
        ) {
            await updateJobData({
                jobData: JSON.parse(newJobData),
                jobId: queueState.active.selectedJob,
            });
        }
    };
</script>

<DataEditor
    class="h-[55vh] rounded-md"
    bind:value={newJobData}
    readOnly={!canEdit}
/>
{#if canEdit && queueState.currentStatus !== "active"}
    <ButtonGroup.Root class="flex justify-between items-center w-full mt-2">
        <div></div>

        <ButtonGroup.ButtonGroup>
            <Button
                class="border-e"
                onclick={updateData}
                disabled={!isJobDataChanges}
            >
                <SquarePen /> Update
            </Button>
        </ButtonGroup.ButtonGroup>
    </ButtonGroup.Root>
{/if}
