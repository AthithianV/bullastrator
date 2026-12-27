<script lang="ts">
    import { goto } from "$app/navigation";
    import { Button } from "ui/button";
    import { Input } from "ui/input";
    import { Label } from "ui/label";
    import AuthCard from "./AuthCard.svelte";
    import { useRegister, useRegistrationStatus } from "../hooks/user.hooks";
    import { Eye } from "@lucide/svelte";
    import { submitOnModEnter } from "shared/helpers/formShortcuts";

    let name = $state("");
    let email = $state("");
    let password = $state("");
    let showPassword = $state(false);

    let submitting = $state(false);
    const register = useRegister();
    // Registration is only open while the instance has no accounts; the first one becomes
    // Global Admin. After that, a Global Admin creates accounts and sends a setup link.
    const registrationStatus = useRegistrationStatus();

    async function submit(event: SubmitEvent) {
        event.preventDefault();
        submitting = true;
        try {
            await register.mutateAsync({ name, email, password });
            await goto("/");
        } finally {
            submitting = false;
        }
    }
</script>

{#if registrationStatus.isPending}
    <div
        class="flex min-h-screen items-center justify-center text-sm text-muted-foreground"
    >
        Checking...
    </div>
{:else if !registrationStatus.data?.open}
    <AuthCard
        title="Registration is closed"
        description="This Bullastrator instance already has an administrator."
    >
        <div class="space-y-5 py-5 text-center text-sm text-muted-foreground">
            <p>
                Accounts are created by a Global Admin, who will send you a
                one-time setup link to choose your password.
            </p>
            <a
                class="text-primary underline-offset-4 hover:underline font-semibold"
                href="/login">Back to log in</a
            >
        </div>
    </AuthCard>
{:else}
<AuthCard
    title="Create the first account"
    description="This account becomes the Global Admin for this instance."
>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <form class="space-y-5 py-5" onsubmit={submit} onkeydown={submitOnModEnter}>
        <div class="space-y-2">
            <Label class="text-muted-foreground" for="name">Name</Label>
            <Input
                class="p-2 focus:border-primary text-sm"
                id="name"
                bind:value={name}
                required
                autocomplete="name"
            />
        </div>
        <div class="space-y-2">
            <Label class="text-muted-foreground" for="email">Email</Label>
            <Input
                class="p-2 focus:border-primary text-sm"
                id="email"
                type="email"
                bind:value={email}
                required
                autocomplete="email"
            />
        </div>
        <div class="space-y-2">
            <Label class="text-muted-foreground" for="password">Password</Label>
            <div class="relative">
                <Input
                    id="password"
                    type={showPassword ? "text" : "password"}
                    class="relative p-2 focus:border-primary focus:text-primary"
                    bind:value={password}
                    required
                    autocomplete="current-password"
                />
                <Button
                    variant="ghost"
                    class="hover:bg-transparent absolute right-0 top-3 text-muted-foreground px-1! py-1! h-4 me-2"
                    onclick={() => (showPassword = !showPassword)}
                    ><Eye /></Button
                >
            </div>
        </div>
        <div class="flex justify-center items-center">
            <Button type="submit" disabled={submitting}>
                {submitting ? "Creating account..." : "Register"}
            </Button>
        </div>

        <p class="text-center text-sm text-muted-foreground">
            Already have an account?
            <a
                class="text-primary underline-offset-4 hover:underline font-semibold"
                href="/login">Log in</a
            >
        </p>
    </form>
</AuthCard>
{/if}
