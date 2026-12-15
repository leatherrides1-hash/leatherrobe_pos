import { render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { App } from './App';
import { formatBpsPercent, formatPkr, paisaToInput, parsePkrToPaisa } from './utils/money';

const invokeMock = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

describe('Phase 1 Desktop UI & Money Utilities', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    window.sessionStorage.clear();
  });

  it('formats PKR paisa and basis points accurately without floats', () => {
    expect(formatPkr(0)).toBe('Rs. 0.00');
    expect(formatPkr(125050)).toBe('Rs. 1,250.50');
    expect(formatPkr(-999)).toBe('-Rs. 9.99');
    expect(formatBpsPercent(500)).toBe('5%');
    expect(formatBpsPercent(1250)).toBe('12.50%');
    expect(parsePkrToPaisa('2,500.50')).toBe(250050);
    expect(parsePkrToPaisa('1500')).toBe(150000);
    expect(parsePkrToPaisa('-10')).toBeNull();
    expect(paisaToInput(250050)).toBe('2500.50');
    expect(paisaToInput(150000)).toBe('1500');
  });

  it('shows initial setup wizard when needsInitialSetup is true', async () => {
    invokeMock.mockResolvedValueOnce({
      needsInitialSetup: true,
      appVersion: '0.1.0',
      deviceId: '01950000-0000-7000-8000-000000000001',
      locations: [
        {
          id: 'loc-fac',
          code: 'FAC-01',
          name: 'LeatherRobeInds Factory',
          locationType: 'FACTORY',
          invoicePrefix: 'FAC1',
          address: '',
          phone: '',
          isActive: true,
        },
        {
          id: 'loc-out',
          code: 'OUT-01',
          name: 'LeatherRobeInds Flagship Outlet',
          locationType: 'OUTLET',
          invoicePrefix: 'OUT1',
          address: '',
          phone: '',
          isActive: true,
        },
      ],
    });

    render(<App />);
    await waitFor(() => {
      expect(screen.getByText(/Initial System Setup/i)).toBeInTheDocument();
    });
    expect(screen.getByText(/Complete Initial Setup/i)).toBeInTheDocument();
  });

  it('shows offline login screen when setup is complete', async () => {
    invokeMock.mockResolvedValueOnce({
      needsInitialSetup: false,
      appVersion: '0.1.0',
      deviceId: '01950000-0000-7000-8000-000000000001',
      locations: [
        {
          id: 'loc-out',
          code: 'OUT-01',
          name: 'LeatherRobeInds Flagship Outlet',
          locationType: 'OUTLET',
          invoicePrefix: 'OUT1',
          address: '',
          phone: '',
          isActive: true,
        },
      ],
    });

    render(<App />);
    await waitFor(() => {
      expect(screen.getByText(/Sign In Offline/i)).toBeInTheDocument();
    });
  });
});
