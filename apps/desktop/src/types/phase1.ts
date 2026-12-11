export interface AppErrorPayload {
  code: string;
  message: string;
}

export interface LocationDto {
  id: string;
  code: string;
  name: string;
  locationType: 'FACTORY' | 'WAREHOUSE' | 'OUTLET';
  invoicePrefix: string;
  address: string;
  phone: string;
  isActive: boolean;
}

export interface BootstrapStatusDto {
  needsInitialSetup: boolean;
  appVersion: string;
  deviceId: string;
  locations: LocationDto[];
}

export interface SessionDto {
  sessionToken: string;
  userId: string;
  username: string;
  fullName: string;
  roleId: string;
  roleName: string;
  maxDiscountBps: number;
  locationId: string;
  locationCode: string;
  locationName: string;
  locationType: 'FACTORY' | 'WAREHOUSE' | 'OUTLET';
  permissions: string[];
}

export interface PermissionDto {
  id: string;
  code: string;
  module: string;
  description: string;
}

export interface RoleDto {
  id: string;
  name: string;
  description: string;
  maxDiscountBps: number;
  isSystem: boolean;
  permissionCodes: string[];
}

export interface UserDto {
  id: string;
  username: string;
  fullName: string;
  roleId: string;
  roleName: string;
  defaultLocationId: string;
  defaultLocationName: string;
  locationIds: string[];
  hasPin: boolean;
  isActive: boolean;
  lastLoginAt: string | null;
  createdAt: string;
}

export interface AuditLogItem {
  id: string;
  locationId: string | null;
  locationName: string | null;
  deviceId: string;
  actorUserId: string | null;
  actorUsername: string | null;
  actorFullName: string | null;
  managerApprovalId: string | null;
  approvedByUsername: string | null;
  approvalReason: string | null;
  action: string;
  entityType: string;
  entityId: string;
  beforeJson: string | null;
  afterJson: string | null;
  createdAt: string;
}

export interface AuditLogPage {
  items: AuditLogItem[];
  total: number;
}

export interface ManagerApprovalDto {
  approvalId: string;
  approvedAt: string;
}
