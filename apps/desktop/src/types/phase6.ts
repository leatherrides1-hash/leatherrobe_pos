export interface SyncStatusDto {
  centralServerUrl: string;
  pendingCount: number;
  failedCount: number;
  syncedCount: number;
  openConflictsCount: number;
  lastSyncAt: string | null;
  lastServerSeq: number;
  lastError: string | null;
}

export interface SyncOutboxItemDto {
  seq: number;
  eventId: string;
  locationId: string;
  entityType: string;
  entityId: string;
  operation: string;
  status: 'PENDING' | 'SYNCED' | 'FAILED';
  retryCount: number;
  lastError: string;
  createdAt: string;
  syncedAt: string | null;
}

export interface SyncConflictDto {
  id: string;
  entityType: string;
  entityId: string;
  localPayloadJson: string;
  serverPayloadJson: string;
  status: 'OPEN' | 'RESOLVED_SERVER' | 'RESOLVED_CLIENT';
  createdAt: string;
}

export interface SyncRunResultDto {
  pushedCount: number;
  pulledCount: number;
  conflictsDetected: number;
  serverSeq: number;
  message: string;
}
