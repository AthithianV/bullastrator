<script lang="ts">
    import { goto } from "$app/navigation";
    import { page } from "$app/state";
    import { Button } from "ui/button";
    import { Input } from "ui/input";
    import { Label } from "ui/label";
    import AuthCard from "./AuthCard.svelte";
    import { useSetPassword } from "../hooks/user.hooks";
    import { Eye } from "@lucide/svelte";
    import { submitOnModEnter } from "shared/helpers/formShortcuts";

    const token = $derived(page.url.searchParams.get("token") ?? "");

    let password = $state("");
    let confirmPassword = $state("");
    let showPassword = $state(false);
    let submitting = $state(false);
    let error = $state<string | null>(null);

    const setPassword = useSetPassword();

    async function submit(event: SubmitEvent) {
        event.preventDefault();
        error = null;
        if (password !== confirmPassword) {
            error = "The two passwords do not match.";
            return;
        }
        submitting = true;
        try {
            await setPassword.mutateAsync({ token, password });
            await goto("/");
        } catch (caught: any) {
            error = caught?.message ?? "Could not set your password.";
        } finally {
            submitting = false;
        }
    }
</script>

{#if !token}
    <AuthCard
        title="Setup link missing"
        description="This page needs the one-time link your administrator sent you."
    >
        <div class="space-y-5 py-5 text-center text-sm text-muted-foreground">
            <p>
                Open the full link you were given, including the part after
                <code>?token=</code>. If it has expired, ask your administrator
                for a new one.
            </p>
            <a
                class="text-primary underline-offset-4 hover:underline font-semibold"
                href="/login">Back to log in</a
            >
        </div>
    </AuthCard>
{:else}
    <AuthCard
        title="Choose your password"
        description="Set a password to finish setting up your account."
    >
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <form
            class="space-y-5 py-5"
            onsubmit={submit}
            onkeydown={submitOnModEnter}
        >
            <div class="space-y-2">
                <Label class="text-muted-foreground" for="password"
                    >Password</Label
                >
                <div class="relative">
                    <Input
                        id="password"
                        type={showPassword ? "text" : "password"}
                        class="relative p-2 focus:border-primary focus:text-primary"
                        bind:value={password}
                        required
                        minlength={8}
                        autocomplete="new-password"
                    />
                    <Button
                        variant="ghost"
                        class="hover:bg-transparent absolute right-0 top-3 text-muted-foreground px-1! py-1! h-4 me-2"
                        onclick={() => (showPassword = !showPassword)}
                        ><Eye /></Button
                    >
                </div>
                <p class="text-xs text-muted-foreground">
                    At least 8 characters.
                </p>
            </div>
            <div class="space-y-2">
                <Label class="text-muted-foreground" for="confirmPassword"
                    >Confirm password</Label
                >
                <Input
                    id="confirmPassword"
                    type={showPassword ? "text" : "password"}
                    class="p-2 focus:border-primary text-sm"
                    bind:value={confirmPassword}
                    required
                    autocomplete="new-password"
                />
            </div>

            {#if error}
                <p class="text-center text-sm text-destructive">{error}</p>
            {/if}

            <div class="flex justify-center items-center">
                <Button type="submit" disabled={submitting}>
                    {submitting ? "Setting password..." : "Set password"}
                </Button>
            </div>
        </form>
    </AuthCard>
{/if}
