<script lang="ts">
    import { Link2, Plus, ShieldCheck, UserRound, Users, X } from "@lucide/svelte";
    import * as Avatar from "shared/components/ui/avatar";
    import * as Resizable from "shared/components/ui/resizable";
    import Separator from "shared/components/ui/separator/separator.svelte";
    import Button from "components/ui/button/button.svelte";
    import DialogWrapper from "components/wrapper/DialogWrapper.svelte";
    import {
        useCreateUser,
        useGetAllUsers,
        useGetSession,
        useReissuePasswordSetupToken,
        useUpdateUserGlobalRole,
    } from "../hooks/user.hooks";
    import type { PasswordSetupGrant } from "../interface";
    import { Input } from "components/ui/input";
    import { Label } from "components/ui/label";
    import CopyButton from "shared/components/actions/CopyButton.svelte";

    import { cn } from "shared/utils";
    import { Badge } from "shared/components/ui/badge";
    import RoleManagement from "./RoleManagement.svelte";

    let open = $state(false),
        selectedUserId = $state<string | null>(null);

    const usersQuery = useGetAllUsers(() => open);
    const users = $derived(usersQuery.data ?? []);

    $effect(() => {
        if (
            users.length > 0 &&
            (!selectedUserId ||
                !users.some((user) => user.id === selectedUserId))
        )
            selectedUserId = users[0].id;
        if (users.length === 0) selectedUserId = null;
    });

    const selectedUser = $derived(
        users.find((user) => user.id === selectedUserId) ?? null,
    );
    const sessionQuery = useGetSession();
    const updateGlobalRole = useUpdateUserGlobalRole();
    const isActorGlobalAdmin = $derived(
        sessionQuery.data?.role === "GLOBAL_ADMIN",
    );
    const isSelectedGlobalAdmin = $derived(
        selectedUser?.role === "GLOBAL_ADMIN",
    );

    const createUser = useCreateUser();
    const reissueSetupToken = useReissuePasswordSetupToken();

    // An admin-created account has no password. The one-time link below is the only way
    // to give it one, and the raw token is never stored, so it is shown exactly once.
    let showCreateForm = $state(false);
    let newUserName = $state("");
    let newUserEmail = $state("");
    let newUserIsAdmin = $state(false);
    let createdGrant = $state<PasswordSetupGrant | null>(null);
    let reissuedGrant = $state<PasswordSetupGrant | null>(null);

    function setupLink(grant: PasswordSetupGrant) {
        return `${window.location.origin}/set-password?token=${encodeURIComponent(grant.setupToken)}`;
    }

    function formatExpiry(grant: PasswordSetupGrant) {
        return new Date(grant.expiresAt + "Z").toLocaleString();
    }

    function resetCreateForm() {
        showCreateForm = false;
        newUserName = "";
        newUserEmail = "";
        newUserIsAdmin = false;
    }

    async function submitCreateUser(event: SubmitEvent) {
        event.preventDefault();
        const grant = await createUser.mutateAsync({
            name: newUserName,
            email: newUserEmail,
            role: newUserIsAdmin ? "GLOBAL_ADMIN" : "USER",
        });
        createdGrant = grant;
        resetCreateForm();
    }

    async function reissueFor(userId: string) {
        reissuedGrant = await reissueSetupToken.mutateAsync(userId);
    }

    function toggleGlobalAdmin() {
        if (!selectedUser || !isActorGlobalAdmin) return;
        if (isSelectedGlobalAdmin && selectedUser.isFirstUser) return;
        updateGlobalRole.mutate({
            userId: selectedUser.id,
            role: isSelectedGlobalAdmin ? "USER" : "GLOBAL_ADMIN",
        });
    }
</script>

<DialogWrapper
    bind:open
    title="User management"
    description="Manage scoped roles for every user"
    contentClass="sm:max-w-[95vw] md:max-w-[90vw] lg:max-w-[80vw] h-[90vh] p-4!"
    bodyClass="flex flex-1 min-h-0 flex-col overflow-hidden bg-card"
>
    {#snippet trigger()}
        <Button
            variant="ghost"
            type="button"
            class="rounded-full p-1.5"
            aria-label="Open user management"
            title="User management"
            onclick={() => (open = true)}
        >
            <Avatar.Root class="size-8">
                <Avatar.Fallback class="bg-background text-primary">
                    <UserRound class="size-4" />
                </Avatar.Fallback>
            </Avatar.Root>
        </Button>
    {/snippet}
    {#snippet children()}
        <Resizable.PaneGroup
            direction="horizontal"
            class="min-h-0 flex-1 gap-0.5 border-none"
        >
            <Resizable.Pane
                defaultSize={25}
                minSize={20}
                maxSize={50}
                class="min-h-0 min-w-0 overflow-y-auto rounded-lg bg-background px-2"
                ><div class="flex items-center justify-between gap-2 py-2">
                    <span
                        class="text-xs font-semibold uppercase tracking-wide text-muted-foreground"
                    >
                        Users
                    </span>
                    {#if isActorGlobalAdmin}
                        <Button
                            type="button"
                            size="sm"
                            variant="ghost"
                            class="h-7 gap-1 px-2 text-xs"
                            onclick={() => {
                                createdGrant = null;
                                showCreateForm = !showCreateForm;
                            }}
                        >
                            {#if showCreateForm}
                                <X class="size-3.5" /> Cancel
                            {:else}
                                <Plus class="size-3.5" /> Add user
                            {/if}
                        </Button>
                    {/if}
                </div>

                {#if showCreateForm}
                    <form
                        class="mb-3 space-y-3 rounded-lg bg-card p-3"
                        onsubmit={submitCreateUser}
                    >
                        <div class="space-y-1">
                            <Label class="text-xs" for="newUserName">Name</Label
                            >
                            <Input
                                id="newUserName"
                                class="h-8 text-sm"
                                bind:value={newUserName}
                                required
                            />
                        </div>
                        <div class="space-y-1">
                            <Label class="text-xs" for="newUserEmail"
                                >Email</Label
                            >
                            <Input
                                id="newUserEmail"
                                type="email"
                                class="h-8 text-sm"
                                bind:value={newUserEmail}
                                required
                            />
                        </div>
                        <label
                            class="flex items-center gap-2 text-xs text-muted-foreground"
                        >
                            <input
                                type="checkbox"
                                bind:checked={newUserIsAdmin}
                            />
                            Make Global Admin
                        </label>
                        <Button
                            type="submit"
                            size="sm"
                            class="w-full"
                            disabled={createUser.isPending}
                        >
                            {createUser.isPending
                                ? "Creating..."
                                : "Create account"}
                        </Button>
                        <p class="text-[11px] leading-snug text-muted-foreground">
                            The account starts with no password. You will get a
                            one-time setup link to pass on.
                        </p>
                    </form>
                {/if}

                {#if createdGrant}
                    {@render setupLinkBox(
                        createdGrant,
                        `Setup link for ${createdGrant.user.email}`,
                        () => (createdGrant = null),
                    )}
                {/if}
                {#each users as user (user.id)}
                    <Button
                        type="button"
                        class={cn(
                            "justify-start w-full items-center gap-3 p-2! h-fit! text-left bg-transparent hover:bg-transparent shadow-none",
                            selectedUserId === user.id &&
                                "bg-card hover:bg-card!",
                        )}
                        variant="ghost"
                        onclick={() => (selectedUserId = user.id)}
                    >
                        <Avatar.Root class="size-8 bg-primary">
                            <Avatar.Fallback class="bg-primary text-black">
                                {user.name.slice(0, 1)}
                            </Avatar.Fallback>
                        </Avatar.Root>
                        <span class="min-w-0 flex-1 overflow-hidden">
                            <span
                                class="flex min-w-0 items-center gap-1.5 text-sm font-medium dark:text-white text-gray-900"
                            >
                                <span class="truncate">{user.name}</span>
                                {#if user.role === "GLOBAL_ADMIN"}
                                    <Badge
                                        variant="secondary"
                                        class="shrink-0 gap-1 border-primary/25 bg-primary/15 px-1.5 py-0 text-[10px] font-semibold text-primary"
                                    >
                                        <ShieldCheck class="size-3" />
                                        Global Admin
                                    </Badge>
                                {/if}
                            </span>
                            <span
                                class="block truncate text-xs text-muted-foreground"
                            >
                                {user.email}
                            </span>
                        </span>
                    </Button>
                {/each}
            </Resizable.Pane>
            <Resizable.Handle class="bg-card" />
            <Resizable.Pane
                defaultSize={65}
                minSize={50}
                class="flex min-h-0 min-w-0 flex-col overflow-hidden rounded-lg bg-background"
            >
                {#if selectedUser}
                    <div class="flex items-center gap-3 px-6 py-5">
                        <Avatar.Root class="size-11 shrink-0">
                            <Avatar.Fallback>
                                {selectedUser.name.slice(0, 1)}
                            </Avatar.Fallback>
                        </Avatar.Root>
                        <div class="min-w-0 flex-1">
                            <div class="flex items-center gap-2">
                                <h2 class="truncate font-semibold">
                                    {selectedUser.name}
                                </h2>
                                {#if isSelectedGlobalAdmin}
                                    <Badge
                                        variant="secondary"
                                        title={selectedUser.isFirstUser
                                            ? "First user (Global Admin cannot be removed)"
                                            : undefined}
                                        class="shrink-0 gap-1 border-primary/25 bg-primary/15 text-primary"
                                    >
                                        <ShieldCheck class="size-3.5" />
                                        Global Admin
                                    </Badge>
                                {/if}
                            </div>
                            <p class="truncate text-sm text-muted-foreground">
                                {selectedUser.email}
                            </p>
                        </div>
                        {#if isActorGlobalAdmin}
                            <Button
                                type="button"
                                size="sm"
                                variant="outline"
                                class="shrink-0 gap-1"
                                disabled={reissueSetupToken.isPending}
                                title="Issue a new one-time password setup link. The previous link stops working."
                                onclick={() => reissueFor(selectedUser.id)}
                            >
                                <Link2 class="size-3.5" />
                                New setup link
                            </Button>
                        {/if}
                        {#if isActorGlobalAdmin && !(isSelectedGlobalAdmin && selectedUser.isFirstUser)}
                            <Button
                                type="button"
                                size="sm"
                                variant={isSelectedGlobalAdmin
                                    ? "outline"
                                    : "default"}
                                class="shrink-0"
                                disabled={updateGlobalRole.isPending}
                                onclick={toggleGlobalAdmin}
                            >
                                {isSelectedGlobalAdmin
                                    ? "Remove Global Admin"
                                    : "Make Global Admin"}
                            </Button>
                        {/if}
                    </div>

                    {#if reissuedGrant && reissuedGrant.user.id === selectedUser.id}
                        <div class="px-6 pb-4">
                            {@render setupLinkBox(
                                reissuedGrant,
                                "New setup link",
                                () => (reissuedGrant = null),
                            )}
                        </div>
                    {/if}

                    <Separator />

                    {#if selectedUserId}
                        <RoleManagement {selectedUserId} />
                    {/if}
                {:else}
                    <div
                        class="flex flex-1 flex-col items-center justify-center px-8 text-center text-muted-foreground"
                    >
                        <Users class="mb-3 size-10 opacity-40" />
                        <p class="font-medium">
                            Select a user to manage access
                        </p>
                    </div>
                {/if}
            </Resizable.Pane>
        </Resizable.PaneGroup>
    {/snippet}
</DialogWrapper>

{#snippet setupLinkBox(
    grant: PasswordSetupGrant,
    title: string,
    dismiss: () => void,
)}
    <div class="mb-3 space-y-2 rounded-lg border border-primary/30 bg-primary/5 p-3">
        <div class="flex items-start justify-between gap-2">
            <span class="text-xs font-semibold text-primary">{title}</span>
            <Button
                type="button"
                size="icon"
                variant="ghost"
                class="size-5 shrink-0"
                aria-label="Dismiss setup link"
                onclick={dismiss}
            >
                <X class="size-3.5" />
            </Button>
        </div>
        <div class="flex items-center gap-1">
            <code
                class="min-w-0 flex-1 truncate rounded bg-background px-2 py-1 text-[11px]"
                title={setupLink(grant)}
            >
                {setupLink(grant)}
            </code>
            <CopyButton value={setupLink(grant)} buttonClass="size-7 shrink-0" />
        </div>
        <p class="text-[11px] leading-snug text-muted-foreground">
            Send this to {grant.user.email} over a channel you trust. It works
            once and expires {formatExpiry(grant)}. It is not shown again.
        </p>
    </div>
{/snippet}
