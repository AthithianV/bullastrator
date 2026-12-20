import { createMutation, createQuery, useQueryClient } from "@tanstack/svelte-query";
import { invokeWrapper } from "shared/helpers/invokeWrapper";
import { runtime } from "shared/runtime";
import { toast } from "svelte-sonner";
import type {
  AuthResponse,
  AuthenticatedSession,
  LoginRequest,
  LogoutResponse,
  RegisterRequest,
  User,
} from "../interface";

export const USER_QUERY_KEY = ["user"];
export const USERS_QUERY_KEY = ["users"];
export const SESSION_QUERY_KEY = ["auth-session"];

export const useGetAllUsers = (enabled: () => boolean = () => true) => {
  return createQuery(() => ({
    queryKey: USERS_QUERY_KEY,
    queryFn: () => invokeWrapper<User[]>("get_all_users"),
    enabled: enabled(),
  }));
};

export const useUpdateUserGlobalRole = () => {
  const queryClient = useQueryClient();

  return createMutation(() => ({
    mutationFn: ({
      userId,
      role,
    }: {
      userId: string;
      role: "USER" | "GLOBAL_ADMIN";
    }) =>
      invokeWrapper<User>("update_user_global_role", {
        userId,
        role,
      }),
    onSuccess: (updatedUser) => {
      queryClient.setQueryData<User[]>(USERS_QUERY_KEY, (oldUsers) =>
        oldUsers?.map((user) =>
          user.id === updatedUser.id ? updatedUser : user,
        ),
      );
      queryClient.invalidateQueries({ queryKey: USERS_QUERY_KEY });
      queryClient.invalidateQueries({ queryKey: SESSION_QUERY_KEY });
      toast.success(
        updatedUser.role === "GLOBAL_ADMIN"
          ? `${updatedUser.name} is now a Global Admin`
          : `Removed Global Admin role from ${updatedUser.name}`,
      );
    },
    onError: (error: Error) => toast.error(error.message),
  }));
};

export const useGetSession = () => {
  return createQuery(() => ({
    queryKey: SESSION_QUERY_KEY,
    queryFn: async (): Promise<AuthenticatedSession> => {
      if (!runtime.isWeb) {
        return { id: "desktop", role: "GLOBAL_ADMIN" };
      }
      return invokeWrapper<AuthenticatedSession>(
        "check_session",
        {},
        {
          shouldToast: false,
          shouldLogResult: false,
        },
      );
    },
    staleTime: 60_000,
    retry: false,
  }));
};

/** Check whether the current HTTP-only session cookie is valid. */
export const useCheckSession = () => {
  const queryClient = useQueryClient();

  return async (): Promise<boolean> => {
    try {
      const session = await invokeWrapper<AuthenticatedSession>(
        "check_session",
        {},
        {
          shouldToast: false,
          shouldLogResult: false,
        },
      );
      queryClient.setQueryData(SESSION_QUERY_KEY, session);
      return true;
    } catch {
      queryClient.removeQueries({ queryKey: SESSION_QUERY_KEY });
      return false;
    }
  };
};

/** Register a new user. */
export const useRegister = () => {
  const queryClient = useQueryClient();

  return createMutation(() => ({
    mutationFn: (data: RegisterRequest) => invokeWrapper<AuthResponse>("register", { data }),
    onSuccess: (response) => {
      queryClient.setQueryData(USER_QUERY_KEY, response.user);
      queryClient.setQueryData<AuthenticatedSession>(SESSION_QUERY_KEY, {
        id: response.user.id,
        role: response.user.role,
      });
      toast.success("Account created successfully");
    },
    onError: (error: Error) => toast.error(error.message),
  }));
};

/** Log in an existing user. */
export const useLogin = () => {
  const queryClient = useQueryClient();

  return createMutation(() => ({
    mutationFn: (data: LoginRequest) => invokeWrapper<AuthResponse>("login", { data }),
    onSuccess: (response) => {
      queryClient.setQueryData(USER_QUERY_KEY, response.user);
      queryClient.setQueryData<AuthenticatedSession>(SESSION_QUERY_KEY, {
        id: response.user.id,
        role: response.user.role,
      });
      toast.success("Logged in successfully");
    },
    onError: (error: Error) => toast.error(error.message),
  }));
};

/** Log out the current user and clear cached user data. */
export const useLogout = () => {
  const queryClient = useQueryClient();

  return createMutation(() => ({
    mutationFn: () => invokeWrapper<LogoutResponse>("logout"),
    onSuccess: () => {
      queryClient.removeQueries({ queryKey: USER_QUERY_KEY });
      queryClient.removeQueries({ queryKey: SESSION_QUERY_KEY });
      queryClient.clear();
      toast.success("Logged out successfully");
    },
    onError: (error: Error) => toast.error(error.message),
  }));
};
