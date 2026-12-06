<script lang="ts">
    import { Boxes, LoaderCircle, Lock } from "@lucide/svelte";
    import * as Card from "ui/card";
    import { Button } from "ui/button";
    import {
        useGetWorkspaces,
        useSetActiveWorkspace,
    } from "workspace/hooks/workspace.hooks";
    import WorkspaceForm from "./WorkspaceForm.svelte";

    import { useGetActiveWorkspace } from "workspace/hooks/workspace.hooks";
    import { useGetSession } from "$lib/features/user/hooks/user.hooks";
    import Badge from "components/ui/badge/badge.svelte";
    import { runtime } from "shared/runtime";

    const activeWorkspace = useGetActiveWorkspace();
    const workspaces = useGetWorkspaces();
    const session = useGetSession();

    let { children } = $props();

    const { mutateAsync: setActiveWorkspace, isPending } =
        useSetActiveWorkspace();

    const hasWorkspaces = $derived((workspaces.data ?? []).length > 0);
    const isGlobalAdmin = $derived(
        !runtime.isWeb || session.data?.role === "GLOBAL_ADMIN",
    );

    async function selectWorkspace(workspaceId: string) {
        await setActiveWorkspace(workspaceId);
    }
</script>

<div class="w-full h-full min-w-0">
    {#if activeWorkspace.isLoading || workspaces.isLoading || (runtime.isWeb && session.isLoading)}
        <div
            class="h-full w-full bg-background rounded-lg flex justify-center items-center"
        >
            <h1>Loading...</h1>
        </div>
    {:else if activeWorkspace.isError || workspaces.isError}
        <div
            class="h-full w-full bg-background rounded-lg flex justify-center items-center"
        >
            <h1>Error Occurred</h1>
            <p>{activeWorkspace.error ?? workspaces.error}</p>
        </div>
    {:else if activeWorkspace.data && !activeWorkspace.isError}
        {@render children()}
    {:else}
        <div class="h-full overflow-auto">
            <div class="h-full rounded-lg bg-background">
                <div
                    class="mx-auto flex min-h-full max-w-2xl flex-col justify-start pt-28"
                >
                    <div class="mb-8 text-center">
                        <div
                            class="mx-auto mb-5 flex size-12 items-center justify-center rounded-2xl bg-primary/10 text-primary ring-1 ring-primary/20"
                        >
                            {#if !hasWorkspaces && !isGlobalAdmin}
                                <Lock class="size-6" strokeWidth={1.8} />
                            {:else}
                                <Boxes class="size-6" strokeWidth={1.8} />
                            {/if}
                        </div>
                        <p
                            class="mb-2 text-xs font-semibold uppercase tracking-[0.2em] text-primary"
                        >
                            {#if hasWorkspaces}
                                Welcome back
                            {:else if isGlobalAdmin}
                                Get started
                            {:else}
                                Workspace required
                            {/if}
                        </p>
                        <h1
                            class="text-3xl font-semibold tracking-tight sm:text-4xl"
                        >
                            {#if hasWorkspaces}
                                Choose a workspace
                            {:else if isGlobalAdmin}
                                Create your first workspace
                            {:else}
                                No workspace access
                            {/if}
                        </h1>
                        <p
                            class="mx-auto mt-3 max-w-xl text-sm leading-6 text-muted-foreground sm:text-base"
                        >
                            {#if hasWorkspaces}
                                Select a workspace to continue where you left
                                off.
                            {:else if isGlobalAdmin}
                                A workspace keeps your connections, queues,
                                jobs, and tabs organized in one focused place.
                            {:else}
                                You do not have access to any workspace yet. Ask
                                a global administrator to assign you to a
                                workspace.
                            {/if}
                        </p>
                    </div>

                    {#if hasWorkspaces}
                        <Card.Root
                            class="overflow-hidden border shadow-sm bg-background"
                        >
                            <Card.Header class="border-b bg-muted/20 ">
                                <Card.Title class="text-base">
                                    Your workspaces
                                </Card.Title>
                                <Card.Description>
                                    Choose one to open the Bullastrator
                                    workspace.
                                </Card.Description>
                            </Card.Header>
                            <Card.Content class="grid gap-2  sm:grid-cols-2">
                                {#each workspaces.data as workspace (workspace.id)}
                                    <Button
                                        variant="ghost"
                                        class="h-auto min-h-18 justify-start gap-3 rounded-lg border px-4 py-3 text-left bg-card hover:bg-card!"
                                        disabled={isPending}
                                        onclick={() =>
                                            selectWorkspace(workspace.id)}
                                    >
                                        <span
                                            class="flex size-10 shrink-0 items-center justify-center rounded-xl text-base font-semibold text-white shadow-sm"
                                            style:background-color={workspace.color ??
                                                "#64748b"}
                                        >
                                            {workspace.name
                                                .substring(0, 1)
                                                .toUpperCase()}
                                        </span>
                                        <span class="min-w-0 flex-1">
                                            <span
                                                class="block truncate font-medium"
                                            >
                                                {workspace.name}
                                            </span>
                                            <Badge
                                                class="mt-1 px-2 text-black block text-xs uppercase tracking-wide"
                                            >
                                                {workspace.role}
                                            </Badge>
                                        </span>
                                        {#if isPending}
                                            <LoaderCircle
                                                class="size-4 shrink-0 animate-spin"
                                            />
                                        {/if}
                                    </Button>
                                {/each}
                            </Card.Content>
                        </Card.Root>
                    {:else if isGlobalAdmin}
                        <div class="rounded-2xl">
                            <WorkspaceForm onComplete={() => {}} />
                        </div>
                        <p
                            class="mt-5 text-center text-xs text-muted-foreground"
                        >
                            You can change the workspace name and appearance
                            later from workspace settings.
                        </p>
                    {/if}
                </div>
            </div>
        </div>
    {/if}
</div>
