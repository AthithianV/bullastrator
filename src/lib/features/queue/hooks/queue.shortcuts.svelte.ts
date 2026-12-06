import { tabStore } from "tabs/store/tabStore.svelte";

type QueueShortcutOptions = {
  tabId: () => string | null;
  toolbar: () => HTMLElement | null;
  hasSelection: () => boolean;
  hasJobsInState: () => boolean;
  canEdit?: () => boolean;
  onPromoteSelected: () => void;
  onPromoteAll: () => void;
  onRetrySelected: () => void;
  onRetryAll: () => void;
  onDeleteSelected: () => void;
  onDeleteAll: () => void;
  onRefresh: () => void;
  onPause: () => void;
};

export function useQueueShortcuts(options: QueueShortcutOptions) {
  const click = (name: string) => {
    options.toolbar()?.querySelector<HTMLElement>(`[data-queue-shortcut="${name}"]`)?.click();
  };

  const focusSearch = () => {
    options.toolbar()?.querySelector<HTMLInputElement>('[data-queue-shortcut="search"]')?.focus();
  };

  const handleShortcut = (event: KeyboardEvent) => {
    if (tabStore.activeTab !== options.tabId()) return;

    // Let dialogs and their form controls handle undo/redo and other
    // browser shortcuts without triggering queue actions underneath.
    if (
      event.target instanceof Element &&
      event.target.closest(
        '[data-slot="dialog-content"], input, textarea, [contenteditable="true"], .cm-editor',
      )
    ) {
      return;
    }

    const modifier = event.metaKey || event.ctrlKey;
    const key = event.key.toLowerCase();
    const isEditable = options.canEdit ? options.canEdit() : true;

    if (modifier && key === "n" && !event.shiftKey) {
      if (!isEditable) return;
      event.preventDefault();
      click("new-job");
    } else if (modifier && key === "t" && !event.shiftKey && !event.altKey) {
      if (!isEditable) return;
      event.preventDefault();
      if (options.hasSelection()) options.onPromoteSelected();
    } else if (modifier && key === "t" && event.shiftKey) {
      if (!isEditable) return;
      event.preventDefault();
      if (options.hasJobsInState()) options.onPromoteAll();
    } else if (modifier && key === "z") {
      if (!isEditable) return;
      event.preventDefault();
      if (event.shiftKey) {
        if (options.hasJobsInState()) options.onRetryAll();
      } else if (options.hasSelection()) {
        options.onRetrySelected();
      }
    } else if (
      !modifier &&
      (event.key === "Delete" || event.key === "Backspace")
    ) {
      if (!isEditable) return;
      event.preventDefault();
      if (event.shiftKey) {
        if (options.hasJobsInState()) options.onDeleteAll();
      } else if (options.hasSelection()) {
        options.onDeleteSelected();
      }
    } else if (modifier && key === "e") {
      event.preventDefault();
      click("export");
    } else if (modifier && key === "f") {
      event.preventDefault();
      if (event.shiftKey) click("filter");
      else focusSearch();
    } else if (modifier && event.shiftKey && key === "r") {
      event.preventDefault();
      options.onRefresh();
    } else if (event.ctrlKey && !event.metaKey && key === "u") {
      if (!isEditable) return;
      event.preventDefault();
      options.onPause();
    }
  };

  $effect(() => {
    window.addEventListener("keydown", handleShortcut);
    return () => window.removeEventListener("keydown", handleShortcut);
  });
}
