// hooks/useChain.ts — Fetches and refreshes the blockchain data.
//
// Polls the API every 5 seconds as a baseline, and also exposes a refetch
// function so WebSocket events (new_block) can trigger an immediate refresh.

import { useState, useEffect, useCallback } from 'react';
import { getChain } from '../api/client';
import type { Block } from '../types';

interface UseChainResult {
  blocks: Block[];
  loading: boolean;
  error: string | null;
  refetch: () => void;
}

/** Fetches the full chain and returns a refetch trigger for WebSocket updates. */
export function useChain(): UseChainResult {
  const [blocks, setBlocks] = useState<Block[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const fetch = useCallback(async () => {
    try {
      const data = await getChain();
      // Show newest blocks first in the explorer
      setBlocks([...data.blocks].reverse());
      setError(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to fetch chain');
    } finally {
      setLoading(false);
    }
  }, []);

  // Initial fetch + poll every 5 seconds
  useEffect(() => {
    fetch();
    const interval = setInterval(fetch, 5000);
    return () => clearInterval(interval);
  }, [fetch]);

  return { blocks, loading, error, refetch: fetch };
}
