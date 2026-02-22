// components/MiningButton.tsx — Triggers block mining with visual feedback.
//
// Shows a spinner while mining is in progress (which can take several seconds
// depending on the current difficulty). Disabled during mining to prevent
// concurrent mine requests.

import { useState } from 'react';
import { mineBlock } from '../api/client';

interface MiningButtonProps {
  onMined?: () => void;
}

export function MiningButton({ onMined }: MiningButtonProps) {
  const [mining, setMining] = useState(false);
  const [lastResult, setLastResult] = useState<string | null>(null);

  const handleMine = async () => {
    setMining(true);
    setLastResult(null);
    try {
      const result = await mineBlock();
      const block = result.block;
      setLastResult(`Block #${block.index} mined! Hash: ${block.hash.slice(0, 12)}...`);
      onMined?.();
    } catch (e) {
      setLastResult(`Mining failed: ${e instanceof Error ? e.message : 'unknown error'}`);
    } finally {
      setMining(false);
    }
  };

  return (
    <div>
      <button
        onClick={handleMine}
        disabled={mining}
        className={`w-full py-3 px-6 rounded-lg font-semibold text-sm transition-all ${
          mining
            ? 'bg-slate-600 text-slate-400 cursor-not-allowed'
            : 'bg-emerald-600 hover:bg-emerald-500 text-white cursor-pointer'
        }`}
      >
        {mining ? (
          <span className="flex items-center justify-center gap-2">
            <svg className="animate-spin h-4 w-4" viewBox="0 0 24 24" fill="none">
              <circle className="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" strokeWidth="4" />
              <path
                className="opacity-75"
                fill="currentColor"
                d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"
              />
            </svg>
            Mining...
          </span>
        ) : (
          'Mine Block'
        )}
      </button>

      {lastResult && (
        <p className={`mt-2 text-xs ${lastResult.startsWith('Mining failed') ? 'text-red-400' : 'text-emerald-400'}`}>
          {lastResult}
        </p>
      )}
    </div>
  );
}
