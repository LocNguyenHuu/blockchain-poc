// components/ChainExplorer.tsx — Left panel: displays the full blockchain.
//
// Fetches blocks on mount and every 5 seconds. Immediately refetches
// when a `new_block` WebSocket event arrives. Blocks are shown newest-first.

import { useChain } from '../hooks/useChain';
import { useWebSocket } from '../hooks/useWebSocket';
import { BlockCard } from './BlockCard';
import type { WebSocketEvent } from '../types';

export function ChainExplorer() {
  const { blocks, loading, error, refetch } = useChain();

  // Subscribe to WebSocket events — refetch chain when a new block arrives
  useWebSocket({
    onMessage: (event: WebSocketEvent) => {
      if (event.type === 'new_block') {
        refetch();
      }
    },
  });

  return (
    <div className="flex flex-col h-full">
      <div className="flex items-center justify-between mb-4">
        <h2 className="text-lg font-semibold text-slate-200">Chain Explorer</h2>
        <div className="flex items-center gap-2">
          {loading && (
            <span className="text-xs text-slate-500 animate-pulse">loading...</span>
          )}
          <span className="text-sm text-slate-400">
            {blocks.length} block{blocks.length !== 1 ? 's' : ''}
          </span>
        </div>
      </div>

      {error && (
        <div className="bg-red-900/20 border border-red-700/50 rounded p-3 mb-4 text-sm text-red-400">
          {error}
        </div>
      )}

      <div className="flex-1 overflow-y-auto pr-1">
        {blocks.length === 0 && !loading ? (
          <div className="text-center text-slate-500 mt-8">No blocks yet</div>
        ) : (
          blocks.map((block) => <BlockCard key={block.hash} block={block} />)
        )}
      </div>
    </div>
  );
}
