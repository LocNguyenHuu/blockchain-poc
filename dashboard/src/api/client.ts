// api/client.ts — Typed fetch wrapper for the Go node REST API.
//
// All functions return typed promises. Errors from the API are thrown
// as Error objects with a descriptive message so components can catch them.
// The Vite dev server proxies /api/* to http://localhost:8080, so these
// relative URLs work in development and production (when co-hosted).

import type {
  Block,
  ChainResponse,
  ChainStats,
  MempoolResponse,
  PeersResponse,
  Transaction,
  Wallet,
} from '../types';

const API_BASE = '/api';

/** Generic fetch helper: throws on non-2xx responses. */
async function apiFetch<T>(url: string, options?: RequestInit): Promise<T> {
  const response = await fetch(`${API_BASE}${url}`, {
    headers: { 'Content-Type': 'application/json' },
    ...options,
  });

  if (!response.ok) {
    const body = await response.json().catch(() => ({ error: response.statusText }));
    throw new Error(body.error ?? `API error: ${response.status}`);
  }

  return response.json() as Promise<T>;
}

/** Fetch the full blockchain. */
export function getChain(): Promise<ChainResponse> {
  return apiFetch<ChainResponse>('/chain');
}

/** Fetch chain statistics (length, difficulty, etc.). */
export function getStats(): Promise<ChainStats> {
  return apiFetch<ChainStats>('/chain/stats');
}

/** Trigger mining of a new block with current mempool transactions. */
export function mineBlock(): Promise<Block> {
  return apiFetch<Block>('/mine', { method: 'POST' });
}

/** Submit a new transaction to the mempool. */
export function submitTransaction(tx: Omit<Transaction, 'id' | 'timestamp'>): Promise<{ id: string; status: string }> {
  return apiFetch('/transactions', {
    method: 'POST',
    body: JSON.stringify(tx),
  });
}

/** Get all transactions currently in the mempool. */
export function getMempool(): Promise<MempoolResponse> {
  return apiFetch<MempoolResponse>('/mempool');
}

/** Generate a new wallet keypair via the Rust engine. */
export function createWallet(): Promise<Wallet> {
  return apiFetch<Wallet>('/wallet/new', { method: 'POST' });
}

/** Get the list of connected P2P peers. */
export function getPeers(): Promise<PeersResponse> {
  return apiFetch<PeersResponse>('/peers');
}
