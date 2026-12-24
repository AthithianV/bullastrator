import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { error as tauriLogError } from "@tauri-apps/plugin-log";
import { toast } from "svelte-sonner";
import { callWebApi, type CommandArgs } from "../apiServices";
import { runtime } from "shared/runtime";

interface InvokeOptions {
  shouldToast?: boolean;
  successMessage?: string;
  errorMessage?: string;
  shouldLogResult?: boolean;
  loadMessage?: string;
}

export async function invokeWrapper<T>(
  cmd: string,
  args: CommandArgs = {},
  options: InvokeOptions = { shouldToast: false },
): Promise<T> {
  const { shouldToast, successMessage, errorMessage, shouldLogResult } = options;

  try {
    const result = runtime.isWeb ? await callWebApi<T>(cmd, args) : await tauriInvoke<T>(cmd, args);

    if (shouldToast) toast.success(successMessage || `${cmd} completed successfully`);
    if (import.meta.env.DEV && shouldLogResult) {
      console.info(`[API Result] ${cmd}`, result);
    }
    return result;
  } catch (err) {
    const errorString = err instanceof Error ? err.message : String(err);
    if (import.meta.env.DEV) {
      console.error(`[API Error] ${cmd}: ${errorString}`);
      if (!runtime.isWeb) {
        void tauriLogError(`[API Error] ${cmd}: ${errorString}`).catch(() => {});
      }
    }
    if (shouldToast) toast.error(errorString || errorMessage || "Something went wrong");
    throw new Error(errorString || errorMessage || "Something went wrong");
  }
}
