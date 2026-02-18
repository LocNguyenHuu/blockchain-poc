// types/index.ts — TypeScript interfaces for all data structures.
//
// These must match the JSON shapes produced by the Go node exactly.
// snake_case field names match the JSON tags in the Go/Rust structs.

export interface Transaction {
  id: string;
  from: string;
  to: string;
  amount: number;
  signature: string;
  timestamp: number;
}

export interface Block {
  index: number;
  timestamp: number;
  transactions: Transaction[];
  previous_hash: string;
  hash: string;
  nonce: number;
  difficulty: number;
}

export interface Wallet {
  public_key: string;
  private_key: string;
}

export interface ChainResponse {
  blocks: Block[];
  length: number;
  difficulty: number;
}

export interface ChainStats {
  length: number;
  tip_hash: string;
  difficulty: number;
  hashrate: number;
  is_mining: boolean;
}

export interface MempoolResponse {
  transactions: Transaction[];
  count: number;
}

export interface PeerInfo {
  address: string;
  connected_at: string;
}

export interface PeersResponse {
  peers: PeerInfo[];
}

// WebSocket event shapes from the Go node
export type WebSocketEventType =
  | 'new_block'
  | 'new_tx'
  | 'peer_update'
  | 'mining_started'
  | 'mining_complete';

export interface WebSocketEvent {
  type: WebSocketEventType;
  data: unknown;
}

export interface MiningCompleteData {
  block_index: number;
  duration_ms: number;
}
