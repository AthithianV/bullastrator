/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly PUBLIC_API_URL?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}

interface BullastratorRuntimeConfig {
  readonly apiUrl?: string;
  readonly themeColor?: string;
}

interface Window {
  __BULLASTRATOR_CONFIG__?: BullastratorRuntimeConfig;
}
