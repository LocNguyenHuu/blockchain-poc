// components/BlockCard.tsx — Displays a single block in the chain explorer.
//
// Shows a summary row (index, hash snippet, timestamp, tx count) by default.
// Clicking the card expands it to show full block details including all transactions.

import { useState } from 'react';
import type { Block } from '../types';

interface BlockCardProps {
  block: Block;
}

/** Formats a Unix timestamp as a human-readable local date/time string. */
function formatTimestamp(ts: number): string {
  return new Date(ts * 1000).toLocaleString();
}

/** Truncates a long hash to first 12 chars + ellipsis for display. */
function shortHash(hash: string): string {
  return `${hash.slice(0, 12)}...`;
}

export function BlockCard({ block }: BlockCardProps) {
  const [expanded, setExpanded] = useState(false);

  const isGenesis = block.index === 0;

  return (
    <div
      className={`border rounded-lg mb-3 overflow-hidden transition-all ${
        isGenesis ? 'border-yellow-500/50' : 'border-slate-600'
      }`}
    >
      {/* Summary row — always visible, click to toggle detail */}
      <button
        className="w-full text-left p-4 hover:bg-slate-700/50 transition-colors"
        onClick={() => setExpanded(!expanded)}
      >
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <span className="text-slate-400 text-sm font-mono w-8 text-right">
              #{block.index}
            </span>
            <span className="font-mono text-emerald-400 text-sm">{shortHash(block.hash)}</span>
            {isGenesis && (
              <span className="text-xs bg-yellow-500/20 text-yellow-400 px-2 py-0.5 rounded">
                genesis
              </span>
            )}
          </div>
          <div className="flex items-center gap-4 text-sm text-slate-400">
            {/* Contract type badges in summary */}
            {block.transactions.some((tx) => tx.tx_type === 'deploy') && (
              <span className="text-xs bg-purple-500/20 text-purple-400 px-1.5 py-0.5 rounded">
                deploy
              </span>
            )}
            {block.transactions.some((tx) => tx.tx_type === 'call') && (
              <span className="text-xs bg-blue-500/20 text-blue-400 px-1.5 py-0.5 rounded">
                call
              </span>
            )}
            <span>{block.transactions.length} tx</span>
            <span>{formatTimestamp(block.timestamp)}</span>
            <span className="text-slate-500">{expanded ? '▲' : '▼'}</span>
          </div>
        </div>
      </button>

      {/* Expanded detail view */}
      {expanded && (
        <div className="border-t border-slate-600 p-4 bg-slate-800/50 space-y-3">
          <div className="grid grid-cols-2 gap-x-4 gap-y-2 text-sm">
            <div className="text-slate-400">Full Hash</div>
            <div className="font-mono text-xs text-emerald-400 break-all">{block.hash}</div>

            <div className="text-slate-400">Previous Hash</div>
            <div className="font-mono text-xs text-slate-400 break-all">{block.previous_hash}</div>

            <div className="text-slate-400">Nonce</div>
            <div className="font-mono text-slate-300">{block.nonce.toLocaleString()}</div>

            <div className="text-slate-400">Difficulty</div>
            <div className="font-mono text-slate-300">{block.difficulty}</div>

            <div className="text-slate-400">Timestamp</div>
            <div className="text-slate-300">{formatTimestamp(block.timestamp)}</div>
          </div>

          {/* Transactions */}
          {block.transactions.length > 0 ? (
            <div>
              <div className="text-slate-400 text-sm mb-2">Transactions</div>
              <div className="space-y-2">
                {block.transactions.map((tx) => (
                  <div key={tx.id} className="bg-slate-700/50 rounded p-3 text-xs font-mono">
                    <div className="flex items-center gap-2 mb-1">
                      <span className="text-slate-400">{tx.id}</span>
                      {tx.tx_type === 'deploy' && (
                        <span className="text-xs bg-purple-500/20 text-purple-400 px-1.5 py-0.5 rounded">
                          deploy
                        </span>
                      )}
                      {tx.tx_type === 'call' && (
                        <span className="text-xs bg-blue-500/20 text-blue-400 px-1.5 py-0.5 rounded">
                          call
                        </span>
                      )}
                      {tx.gas_limit ? (
                        <span className="text-xs text-slate-500">gas: {tx.gas_limit}</span>
                      ) : null}
                    </div>
                    <div className="flex justify-between items-center">
                      <div className="text-slate-300">
                        <span className="text-slate-500">from</span> {tx.from.slice(0, 16)}...
                      </div>
                      {tx.amount > 0 && (
                        <div className="text-emerald-400 font-semibold">+{tx.amount}</div>
                      )}
                      {tx.to ? (
                        <div className="text-slate-300">
                          <span className="text-slate-500">to</span> {tx.to.slice(0, 16)}...
                        </div>
                      ) : (
                        <div className="text-purple-400">new contract</div>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          ) : (
            <div className="text-slate-500 text-sm italic">No transactions in this block</div>
          )}
        </div>
      )}
    </div>
  );
}
