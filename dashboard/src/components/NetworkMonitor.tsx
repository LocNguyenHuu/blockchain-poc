// components/NetworkMonitor.tsx — Right panel: network status and mining controls.
//
// Shows:
//   - Chain stats (length, difficulty)
//   - Connected P2P peers
//   - Mining button with live feedback
//   - WebSocket connection status

import { useState, useEffect, useCallback } from 'react';
import { getStats, getPeers } from '../api/client';
import { useWebSocket } from '../hooks/useWebSocket';
import { MiningButton } from './MiningButton';
import type { ChainStats, PeerInfo, WebSocketEvent, MiningCompleteData } from '../types';

export function NetworkMonitor() {
  const [stats, setStats] = useState<ChainStats | null>(null);
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [wsConnected, setWsConnected] = useState(false);
  const [lastBlock, setLastBlock] = useState<{ index: number; duration_ms: number } | null>(null);

  const fetchStats = useCallback(async () => {
    try {
      const s = await getStats();
      setStats(s);
    } catch {
      // Silently ignore
    }
  }, []);

  const fetchPeers = useCallback(async () => {
    try {
      const data = await getPeers();
      setPeers(data.peers ?? []);
    } catch {
      // Silently ignore
    }
  }, []);

  // Poll stats and peers every 10 seconds
  useEffect(() => {
    fetchStats();
    fetchPeers();
    const interval = setInterval(() => {
      fetchStats();
      fetchPeers();
    }, 10000);
    return () => clearInterval(interval);
  }, [fetchStats, fetchPeers]);

  useWebSocket({
    onMessage: (event: WebSocketEvent) => {
      setWsConnected(true);
      if (event.type === 'new_block') {
        fetchStats();
      }
      if (event.type === 'mining_complete') {
        const data = event.data as MiningCompleteData;
        setLastBlock({ index: data.block_index, duration_ms: data.duration_ms });
      }
      if (event.type === 'peer_update') {
        fetchPeers();
      }
    },
  });

  return (
    <div className="flex flex-col h-full space-y-4">
      <div className="flex items-center justify-between">
        <h2 className="text-lg font-semibold text-slate-200">Network</h2>
        <div className="flex items-center gap-1.5">
          <div className={`w-2 h-2 rounded-full ${wsConnected ? 'bg-emerald-400' : 'bg-slate-500'}`} />
          <span className="text-xs text-slate-400">{wsConnected ? 'live' : 'connecting...'}</span>
        </div>
      </div>

      {/* Chain Stats */}
      <div className="bg-slate-800 rounded-lg p-4 space-y-3">
        <h3 className="text-sm font-medium text-slate-300">Chain Stats</h3>
        {stats ? (
          <div className="grid grid-cols-2 gap-2 text-sm">
            <div className="text-slate-400">Height</div>
            <div className="text-slate-200 font-mono">{stats.length}</div>
            <div className="text-slate-400">Difficulty</div>
            <div className="text-slate-200 font-mono">{stats.difficulty}</div>
            <div className="text-slate-400">Tip Hash</div>
            <div className="text-emerald-400 font-mono text-xs">{stats.tip_hash?.slice(0, 12)}...</div>
          </div>
        ) : (
          <div className="text-slate-500 text-sm">Loading...</div>
        )}
      </div>

      {/* Mining */}
      <div className="bg-slate-800 rounded-lg p-4 space-y-3">
        <h3 className="text-sm font-medium text-slate-300">Mining</h3>
        <MiningButton onMined={fetchStats} />
        {lastBlock && (
          <div className="text-xs text-slate-400">
            Last: block #{lastBlock.index} in {(lastBlock.duration_ms / 1000).toFixed(1)}s
          </div>
        )}
      </div>

      {/* Connected Peers */}
      <div className="flex-1 bg-slate-800 rounded-lg p-4 overflow-hidden flex flex-col">
        <h3 className="text-sm font-medium text-slate-300 mb-3">
          Peers <span className="text-slate-500">({peers.length})</span>
        </h3>
        <div className="flex-1 overflow-y-auto space-y-2">
          {peers.length === 0 ? (
            <p className="text-slate-500 text-xs italic">No connected peers</p>
          ) : (
            peers.map((peer) => (
              <div key={peer.address} className="bg-slate-700/50 rounded p-2 text-xs">
                <div className="text-slate-200 font-mono">{peer.address}</div>
                <div className="text-slate-500">{peer.connected_at}</div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
