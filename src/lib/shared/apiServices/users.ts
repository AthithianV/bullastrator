import type { WebCommand } from ".";

// ../../../../crates/bullastrator_web/src/routes/user.rs
export const USER_ROUTES: Record<string, WebCommand> = {
  get_all_users: {
    method: "GET",
    path: () => "/users",
  },
  update_user_global_role: {
    method: "PATCH",
    path: (args) => `/users/${encodeURIComponent(args.userId)}/role`,
    body: (args) => ({ role: args.role }),
  },
  get_user_roles: {
    method: "GET",
    path: () => "/roles",
    query: (args) => ({
      userId: args.userId,
      entityType: args.entityType,
      search: args.search,
      offset: args.offset,
      limit: args.limit,
    }),
  },
  get_role_options: {
    method: "GET",
    path: () => "/roles/options",
    query: (args) => ({
      entityType: args.entityType,
      userId: args.userId,
      offset: args.offset,
      limit: args.limit,
      search: args.search,
      connectionId: args.connectionId,
    }),
  },
  create_user_role: {
    method: "POST",
    path: () => "/roles",
    body: (args) => args.data,
  },
  update_user_role: {
    method: "PATCH",
    path: (args) => `/roles/${encodeURIComponent(args.id)}`,
    body: (args) => args.data,
  },
  delete_user_role: {
    method: "DELETE",
    path: (args) => `/roles/${encodeURIComponent(args.id)}`,
  },
  check_session: {
    method: "GET",
    path: () => "/auth/session",
  },
  register: {
    method: "POST",
    path: () => "/auth/register",
    body: (args) => args.data,
  },
  get_registration_status: {
    method: "GET",
    path: () => "/auth/register",
  },
  create_user: {
    method: "POST",
    path: () => "/users",
    body: (args) => args.data,
  },
  reissue_password_setup_token: {
    method: "POST",
    path: (args) => `/users/${encodeURIComponent(args.userId)}/setup-token`,
  },
  set_password: {
    method: "POST",
    path: () => "/auth/set-password",
    body: (args) => args.data,
  },
  login: {
    method: "POST",
    path: () => "/auth/login",
    body: (args) => args.data,
  },
  logout: {
    method: "POST",
    path: () => "/auth/logout",
  },
};
