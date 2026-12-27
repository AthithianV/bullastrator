export interface RegisterRequest {
  name: string;
  email: string;
  password: string;
}

export interface CreateUserRequest {
  name: string;
  email: string;
  role?: "USER" | "GLOBAL_ADMIN";
}

export interface SetPasswordRequest {
  token: string;
  password: string;
}

/** Returned once when an admin creates an account or reissues its setup link. */
export interface PasswordSetupGrant {
  user: User;
  setupToken: string;
  expiresAt: string;
}

export interface RegistrationStatus {
  open: boolean;
}

export interface LoginRequest {
  email: string;
  password: string;
}

export interface User {
  id: string;
  name: string;
  email: string;
  image: string | null;
  role: "USER" | "GLOBAL_ADMIN";
  isFirstUser?: boolean;
}

export type AccessScope = "SELECTED" | "ALL";
export type RoleEntityType = "WORKSPACE" | "CONNECTION" | "FOLDER" | "QUEUE";

export interface UserRole {
  id: string;
  userId: string;
  entityType: RoleEntityType;
  entityId: string;
  entityName: string;
  role: string;
  workspaceId?: string | null;
  workspaceName?: string | null;
  connectionId?: string | null;
  connectionName?: string | null;
  folderScope?: AccessScope | null;
  queueScope?: AccessScope | null;
}

export interface RoleEntityOption {
  id: string;
  name: string;
  workspaceId?: string | null;
  workspaceName?: string | null;
  connectionId?: string | null;
  connectionName?: string | null;
}

export interface Paginated<T> {
  items: T[];
  nextOffset: number | null;
  hasMore: boolean;
}

export interface AuthResponse {
  user: User;
  token: string;
  expiresAt: string;
}

export interface AuthenticatedSession {
  id: string;
  role: "USER" | "GLOBAL_ADMIN";
}

export interface LogoutResponse {
  revoked: boolean;
}
