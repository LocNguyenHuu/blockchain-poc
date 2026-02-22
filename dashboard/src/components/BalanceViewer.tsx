// components/BalanceViewer.tsx — Displays the token balance for a wallet address.
//
// Fetches the balance from the Rust engine via the Go node proxy.
// Auto-refreshes when a new_block WebSocket event arrives (balances may change
// after mining due to mining rewards or transaction execution).

import { useState, useEffect, useCallback } from 'react';
import { getBalance } from '../api/client';
import { useWebSocket } from '../hooks/useWebSocket';
import type { WebSocketEvent } from '../types';

interface BalanceViewerProps {
  address: string;
}

export function BalanceViewer({ address }: BalanceViewerProps) {
  const [balance, setBalance] = useState<number | null>(null);

  const fetchBalance = useCallback(async () => {
    try {
      const data = await getBalance(address);
      setBalance(data.balance);
    } catch {
      // Silently ignore — balance display is non-critical
    }
  }, [address]);

  // Fetch on mount and when address changes
  useEffect(() => {
    fetchBalance();
  }, [fetchBalance]);

  // Refresh when a new block is mined (balances may have changed)
  useWebSocket({
    onMessage: (event: WebSocketEvent) => {
      if (event.type === 'new_block') {
        fetchBalance();
      }
    },
  });

  if (balance === null) return null;

  // Convert from hundredths to display value (5000 → 50.00)
  const displayBalance = (balance / 100).toFixed(2);

  return (
    <div className="flex items-center justify-between bg-slate-700/50 rounded px-3 py-2">
      <span className="text-xs text-slate-400">Balance</span>
      <span className="text-sm font-mono text-emerald-400">{displayBalance} tokens</span>
    </div>
  );
}
