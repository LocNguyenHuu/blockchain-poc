// api/client.ts — Typed fetch wrapper for the Go node REST API.
//
// All functions return typed promises. Errors from the API are thrown
// as Error objects with a descriptive message so components can catch them.
// The Vite dev server proxies /api/* to http://localhost:8080, so these
// relative URLs work in development and production (when co-hosted).

import type {
  BalanceResponse,
  ChainResponse,
  ChainStats,
  ContractResponse,
  ExecutionResult,
  MempoolResponse,
  MineResponse,
  ParseResponse,
  PeersResponse,
  StateResponse,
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
export function mineBlock(minerAddress?: string): Promise<MineResponse> {
  return apiFetch<MineResponse>('/mine', {
    method: 'POST',
    body: minerAddress ? JSON.stringify({ miner_address: minerAddress }) : undefined,
  });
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

/** Fetch the full world state (balances and contracts). */
export function getState(): Promise<StateResponse> {
  return apiFetch<StateResponse>('/state');
}

/** Fetch the token balance for a single account address. */
export function getBalance(address: string): Promise<BalanceResponse> {
  return apiFetch<BalanceResponse>(`/state/balance/${address}`);
}

/** Fetch details about a deployed contract. */
export function getContract(address: string): Promise<ContractResponse> {
  return apiFetch<ContractResponse>(`/state/contract/${address}`);
}

/** Validate assembly code without executing it. */
export function parseProgram(code: string): Promise<ParseResponse> {
  return apiFetch<ParseResponse>('/vm/parse', {
    method: 'POST',
    body: JSON.stringify({ code }),
  });
}

/** Dry-run a contract execution without persisting state changes. */
export function executeContract(
  address: string,
  caller: string,
  gasLimit: number,
  callValue?: number,
): Promise<ExecutionResult> {
  return apiFetch<ExecutionResult>('/contracts/execute', {
    method: 'POST',
    body: JSON.stringify({
      address,
      caller,
      gas_limit: gasLimit,
      call_value: callValue ?? 0,
    }),
  });
}

/** Submit a deploy transaction to the mempool. */
export function deployContract(
  from: string,
  code: string,
  gasLimit: number,
  amount?: number,
): Promise<{ id: string; status: string }> {
  return apiFetch('/transactions', {
    method: 'POST',
    body: JSON.stringify({
      from,
      to: '',
      amount: amount ?? 0,
      signature: 'poc-placeholder-signature',
      tx_type: 'deploy',
      data: code,
      gas_limit: gasLimit,
    }),
  });
}

/** Submit a call transaction to the mempool. */
export function callContract(
  from: string,
  contractAddress: string,
  gasLimit: number,
  amount?: number,
): Promise<{ id: string; status: string }> {
  return apiFetch('/transactions', {
    method: 'POST',
    body: JSON.stringify({
      from,
      to: contractAddress,
      amount: amount ?? 0,
      signature: 'poc-placeholder-signature',
      tx_type: 'call',
      gas_limit: gasLimit,
    }),
  });
}
