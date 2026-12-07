<script lang="ts">
    import "$lib/styles/app.css";
    import "shared/stores/theme.svelte";

    import { Toaster } from "ui/sonner";

    import { browser } from "$app/environment";
    import { QueryClient, QueryClientProvider } from "@tanstack/svelte-query";
    import TooltipProvider from "ui/tooltip/tooltip-provider.svelte";
    import ConfirmActionDialog from "$lib/shared/components/ConfirmActionDialog.svelte";
    import { getRuntimeConfig } from "shared/runtime";

    if (browser) {
        const themeColor = getRuntimeConfig()?.themeColor?.trim();
        if (themeColor && themeColor.toUpperCase() !== "#00CADB") {
            document.documentElement.style.setProperty("--primary", themeColor);
            document.documentElement.style.setProperty(
                "--accent-foreground",
                themeColor,
            );
        }
    }

    const queryClient = new QueryClient({
        defaultOptions: {
            queries: {
                enabled: browser,
                refetchOnWindowFocus: false,
            },
        },
    });
    let { children } = $props();
</script>

<QueryClientProvider client={queryClient}>
    <Toaster />
    <ConfirmActionDialog />
    <TooltipProvider>
        <main class="w-full fixed top-0 bg-card select-none min-w-0">
            {@render children()}
        </main>
    </TooltipProvider>
</QueryClientProvider>
