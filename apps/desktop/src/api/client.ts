import { invoke } from '@tauri-apps/api/core';
import type {
  AppErrorPayload,
  AuditLogPage,
  BootstrapStatusDto,
  LocationDto,
  ManagerApprovalDto,
  PermissionDto,
  RoleDto,
  SessionDto,
  UserDto,
} from '../types/phase1';

export class ApiError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = 'ApiError';
    this.code = code;
  }
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    if (typeof err === 'object' && err !== null && 'code' in err && 'message' in err) {
      const payload = err as AppErrorPayload;
      throw new ApiError(payload.code, payload.message);
    }
    throw new ApiError('UNKNOWN_ERROR', String(err));
  }
}

export const api = {
  getBootstrapStatus: () => call<BootstrapStatusDto>('get_bootstrap_status'),

  initializeAdmin: (input: {
    username: string;
    fullName: string;
    password: string;
    pin?: string;
    factoryName?: string;
    outletName?: string;
  }) => call<SessionDto>('initialize_admin', { input }),

  login: (input: { username: string; password: string; locationId: string }) =>
    call<SessionDto>('login', { input }),

  logout: (sessionToken: string) => call<void>('logout', { sessionToken }),

  getCurrentSession: (sessionToken: string) =>
    call<SessionDto>('get_current_session', { sessionToken }),

  changeOwnPassword: (
    sessionToken: string,
    input: { currentPassword: string; newPassword: string },
  ) => call<void>('change_own_password', { sessionToken, input }),

  verifyManagerApproval: (
    sessionToken: string,
    input: {
      managerUsername: string;
      managerSecret: string;
      actionType: string;
      targetEntity: string;
      targetId: string;
      reason: string;
    },
  ) => call<ManagerApprovalDto>('verify_manager_approval', { sessionToken, input }),

  listLocations: (sessionToken: string) =>
    call<LocationDto[]>('list_locations', { sessionToken }),

  listPermissions: (sessionToken: string) =>
    call<PermissionDto[]>('list_permissions', { sessionToken }),

  listRoles: (sessionToken: string) => call<RoleDto[]>('list_roles', { sessionToken }),

  updateRolePermissions: (
    sessionToken: string,
    input: { roleId: string; maxDiscountBps: number; permissionCodes: string[] },
  ) => call<RoleDto>('update_role_permissions', { sessionToken, input }),

  listUsers: (sessionToken: string) => call<UserDto[]>('list_users', { sessionToken }),

  createUser: (
    sessionToken: string,
    input: {
      username: string;
      fullName: string;
      password: string;
      pin?: string;
      roleId: string;
      defaultLocationId: string;
      locationIds: string[];
    },
  ) => call<UserDto>('create_user', { sessionToken, input }),

  updateUser: (
    sessionToken: string,
    input: {
      userId: string;
      fullName: string;
      roleId: string;
      defaultLocationId: string;
      locationIds: string[];
      isActive: boolean;
      resetPassword?: string;
      resetPin?: string;
    },
  ) => call<UserDto>('update_user', { sessionToken, input }),

  listAuditLogs: (
    sessionToken: string,
    filter: {
      locationId?: string;
      action?: string;
      entityType?: string;
      search?: string;
      limit?: number;
      offset?: number;
    },
  ) => call<AuditLogPage>('list_audit_logs', { sessionToken, filter }),
};
