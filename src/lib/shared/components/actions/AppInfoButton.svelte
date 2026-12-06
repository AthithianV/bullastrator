<script lang="ts">
    import { onMount } from "svelte";
    import { getVersion } from "@tauri-apps/api/app";
    import { openUrl } from "@tauri-apps/plugin-opener";
    import { ExternalLink, Info, Star } from "@lucide/svelte";
    import Badge from "components/ui/badge/badge.svelte";
    import Separator from "components/ui/separator/separator.svelte";
    import DialogWrapper from "components/wrapper/DialogWrapper.svelte";
    import { runtime } from "shared/runtime";
    import {
        parseLatestChangelog,
        tokenizeInlineMarkdown,
    } from "shared/helpers/changelog";
    import desktopChangelogRaw from "../../../../../CHANGELOG.md?raw";
    import webChangelogRaw from "../../../../../CHANGELOG.web.md?raw";
    import packageInfo from "../../../../../package.json";

    const APP_NAME = "Bullastrator";
    const APP_TAGLINE = "Aquarium of Queues";
    const GITHUB_REPO_URL = "https://github.com/athithianv/bullastrator";

    let open = $state(false);
    let appVersion = $state(packageInfo.version);

    const isDesktop = runtime.isDesktop;
    const latestRelease = parseLatestChangelog(
        isDesktop ? desktopChangelogRaw : webChangelogRaw,
    );

    onMount(async () => {
        if (!isDesktop) return;
        try {
            appVersion = await getVersion();
        } catch {
            appVersion = packageInfo.version;
        }
    });

    async function handleOpenGitHub(event: MouseEvent) {
        if (!isDesktop) return;
        event.preventDefault();
        try {
            await openUrl(GITHUB_REPO_URL);
        } catch {
            window.open(GITHUB_REPO_URL, "_blank", "noopener,noreferrer");
        }
    }
</script>

{#snippet formattedText(text: string)}
    {#each tokenizeInlineMarkdown(text) as span}
        {#if span.type === "bold"}
            <strong class="font-semibold text-foreground">{span.value}</strong>
        {:else if span.type === "code"}
            <code
                class="rounded bg-muted px-1 py-0.5 font-mono text-[11px] text-foreground"
            >
                {span.value}
            </code>
        {:else}
            {span.value}
        {/if}
    {/each}
{/snippet}

<DialogWrapper
    bind:open
    title={`About ${APP_NAME}`}
    description="Version details, latest release notes, and repository link."
    triggerClass="rounded-sm h-8 w-8 p-0 flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-transparent dark:hover:bg-transparent transition-all active:scale-90"
    contentClass="sm:max-w-[580px] md:max-w-[620px] lg:max-w-[640px] max-h-[85vh]"
    bodyClass="min-h-0 flex-auto max-h-[70vh] overflow-y-auto bg-background p-5 border"
>
    {#snippet trigger()}
        <span
            class="flex h-full w-full items-center justify-center"
            title={`About ${APP_NAME}`}
            aria-label={`About ${APP_NAME}`}
        >
            <Info style="width:1.1rem;height:1.1rem;" stroke-width={2.5} />
        </span>
    {/snippet}

    {#snippet children()}
        <div class="space-y-4">
            <div
                class="flex flex-wrap items-center justify-between gap-4 rounded-lg border bg-card/60 p-4"
            >
                <div class="flex items-center gap-3.5">
                    <img
                        src="/logo.png"
                        alt={`${APP_NAME} logo`}
                        class="size-12 rounded-xl border border-border/60 object-cover shadow-sm"
                    />
                    <div class="space-y-1">
                        <div class="flex items-center gap-2">
                            <h3
                                class="text-lg font-black tracking-tight text-foreground italic"
                            >
                                {APP_NAME}
                            </h3>
                            <Badge
                                variant="secondary"
                                class="font-mono text-xs px-2 py-0.5"
                            >
                                {isDesktop ? "Desktop" : "Web"} v{appVersion}
                            </Badge>
                        </div>
                        <p class="text-xs text-muted-foreground">
                            {APP_TAGLINE}
                        </p>
                    </div>
                </div>

                <a
                    href={GITHUB_REPO_URL}
                    target="_blank"
                    rel="noopener noreferrer"
                    onclick={handleOpenGitHub}
                    class="inline-flex items-center gap-2 rounded-md border bg-background px-3 py-1.5 text-xs font-semibold text-foreground shadow-xs transition-colors hover:bg-accent hover:text-accent-foreground"
                >
                    <Star class="size-3.5 fill-yellow-400 text-yellow-400" />
                    <span>Star on GitHub</span>
                    <ExternalLink class="size-3 text-muted-foreground" />
                </a>
            </div>

            <Separator />

            <div class="space-y-3">
                <div class="flex items-center justify-between gap-2">
                    <h4
                        class="text-xs font-semibold uppercase tracking-wider text-muted-foreground"
                    >
                        {isDesktop
                            ? "Latest Desktop Changelog"
                            : "Latest Web Changelog"}
                    </h4>
                    {#if latestRelease}
                        <span class="text-xs text-muted-foreground font-mono">
                            v{latestRelease.version}
                            {#if latestRelease.date}
                                · {latestRelease.date}
                            {/if}
                        </span>
                    {/if}
                </div>

                {#if latestRelease}
                    <div class="space-y-4">
                        {#each latestRelease.sections as section}
                            <div class="space-y-1.5">
                                {#if section.heading}
                                    <h5
                                        class="text-xs font-semibold text-primary uppercase tracking-wide"
                                    >
                                        {section.heading}
                                    </h5>
                                {/if}
                                <ul
                                    class="list-disc space-y-1.5 pl-4 text-xs leading-relaxed text-muted-foreground"
                                >
                                    {#each section.items as item}
                                        <li>
                                            <span>
                                                {@render formattedText(
                                                    item.text,
                                                )}
                                            </span>
                                            {#if item.subitems.length > 0}
                                                <ul
                                                    class="mt-1 list-[circle] space-y-1 pl-4"
                                                >
                                                    {#each item.subitems as subitem}
                                                        <li>
                                                            {@render formattedText(
                                                                subitem,
                                                            )}
                                                        </li>
                                                    {/each}
                                                </ul>
                                            {/if}
                                        </li>
                                    {/each}
                                </ul>
                            </div>
                        {/each}
                    </div>
                {:else}
                    <p class="text-xs text-muted-foreground">
                        No changelog entries found.
                    </p>
                {/if}
            </div>
        </div>
    {/snippet}
</DialogWrapper>
