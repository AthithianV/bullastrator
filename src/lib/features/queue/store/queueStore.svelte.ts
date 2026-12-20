export type ActiveNodeType = "connection" | "folder" | "queue" | null;

class QueueStore {
  activeNode: string = $state("");
  activeNodeType: ActiveNodeType = $state(null);
  activeConnectionId: string | null = $state(null);
  activeFolderId: string | null = $state(null);
  activeFolderIsDefault: boolean = $state(false);
  isSyncing: boolean = $state(false);
  connectionOnSync = $state<string | null>(null);

  setActiveNode(node: string) {
    this.activeNode = node;
  }

  selectConnection(connectionId: string) {
    this.activeNode = connectionId;
    this.activeNodeType = "connection";
    this.activeConnectionId = connectionId;
    this.activeFolderId = null;
    this.activeFolderIsDefault = false;
  }

  selectFolder(
    folderId: string,
    connectionId: string,
    title: string,
    isDefault: boolean,
  ) {
    this.activeNode = `${folderId}-${title}`;
    this.activeNodeType = "folder";
    this.activeConnectionId = connectionId;
    this.activeFolderId = folderId;
    this.activeFolderIsDefault = isDefault;
  }

  selectQueue(queueId: string, connectionId: string) {
    this.activeNode = queueId;
    this.activeNodeType = "queue";
    this.activeConnectionId = connectionId;
    this.activeFolderId = null;
    this.activeFolderIsDefault = false;
  }

  clearSelection() {
    this.activeNode = "";
    this.activeNodeType = null;
    this.activeConnectionId = null;
    this.activeFolderId = null;
    this.activeFolderIsDefault = false;
  }

  isConnectionSyncing(connectionId: string, rowIsSyncing = false) {
    return (
      rowIsSyncing ||
      (this.isSyncing && this.connectionOnSync === connectionId)
    );
  }

  makeActive(node: string) {
    return this.activeNode === node
      ? "bg-card  hover:bg-card rounded"
      : "hover:bg-slate-500/20 text-foreground/80 rounded";
  }
}

export const queueStore = new QueueStore();
