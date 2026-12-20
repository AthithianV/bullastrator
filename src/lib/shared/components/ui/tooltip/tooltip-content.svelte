<script lang="ts">
    import { Tooltip as TooltipPrimitive } from "bits-ui";
    import { cn } from "shared/utils.js";
    import TooltipPortal from "./tooltip-portal.svelte";
    import type { ComponentProps } from "svelte";
    import type { WithoutChildrenOrChild } from "shared/utils.js";

    let {
        ref = $bindable(null),
        class: className,
        sideOffset = 6,
        side = "top",
        children,
        arrowClasses,
        portalProps,
        ...restProps
    }: TooltipPrimitive.ContentProps & {
        arrowClasses?: string;
        portalProps?: WithoutChildrenOrChild<
            ComponentProps<typeof TooltipPortal>
        >;
    } = $props();
</script>

<TooltipPortal {...portalProps}>
    <TooltipPrimitive.Content
        bind:ref
        data-slot="tooltip-content"
        {sideOffset}
        {side}
        class={cn(
            "bg-card text-black border dark:text-white animate-in fade-in-0 zoom-in-95 data-[state=closed]:animate-out data-[state=closed]:fade-out-0 data-[state=closed]:zoom-out-95 data-[side=bottom]:slide-in-from-top-2 data-[side=left]:slide-in-from-end-2 data-[side=right]:slide-in-from-start-2 data-[side=top]:slide-in-from-bottom-2 z-50 w-fit max-w-md max-h-48 overflow-auto break-words origin-(--bits-tooltip-content-transform-origin) rounded-sm px-3 py-1.5 text-xs",
            className,
        )}
        {...restProps}
    >
        {@render children?.()}
    </TooltipPrimitive.Content>
</TooltipPortal>
