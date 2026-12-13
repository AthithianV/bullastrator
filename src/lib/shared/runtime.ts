// src/lib/shared/runtime.ts
import { isTauri } from "@tauri-apps/api/core";

export interface BullastratorRuntimeConfig {
    readonly apiUrl?: string;
    readonly themeColor?: string;
}

declare global {
    interface Window {
        __BULLASTRATOR_CONFIG__?: BullastratorRuntimeConfig;
    }
}

export function getRuntimeConfig(): BullastratorRuntimeConfig | undefined {
    if (typeof window === "undefined") {
        return undefined;
    }
    return (window as Window & { __BULLASTRATOR_CONFIG__?: BullastratorRuntimeConfig })
        .__BULLASTRATOR_CONFIG__;
}

export const runtime = {
    get isDesktop() {
        return isTauri();
    },
    get isWeb() {
        return !isTauri();
    },
};
