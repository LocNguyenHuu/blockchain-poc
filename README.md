# Blockchain POC

> A minimal, educational blockchain protocol built across three languages — each chosen for what it does best.

![Rust](https://img.shields.io/badge/Rust-1.75%2B-orange?logo=rust)
![Go](https://img.shields.io/badge/Go-1.21%2B-00ADD8?logo=go)
![TypeScript](https://img.shields.io/badge/TypeScript-5.x-3178C6?logo=typescript)
![React](https://img.shields.io/badge/React-18-61DAFB?logo=react)
![Docker](https://img.shields.io/badge/Docker-Compose-2496ED?logo=docker)

---

## Table of Contents

1. [What Is This?](#1-what-is-this)
2. [Core Algorithms & Cryptography](#2-core-algorithms--cryptography)
3. [System Architecture](#3-system-architecture)
4. [Software Architecture Per Service](#4-software-architecture-per-service)
5. [Data Flow Walkthroughs](#5-data-flow-walkthroughs)
6. [JSON Data Contracts](#6-json-data-contracts)
7. [API Reference](#7-api-reference)
8. [Why This Tech Stack?](#8-why-this-tech-stack)
9. [Project Structure](#9-project-structure)
10. [Prerequisites](#10-prerequisites)
11. [Getting Started](#11-getting-started)
12. [Step-by-Step Walkthrough](#12-step-by-step-walkthrough)
13. [Running Tests](#13-running-tests)
14. [Environment Variables](#14-environment-variables)
15. [Known Limitations](#15-known-limitations)
16. [Learning Resources](#16-learning-resources)

---

## 1. What Is This?

### The Business Problem

Most digital systems trust a central authority — a bank, a company, a server — to maintain records honestly. What if you want a record that *no single party controls*, that anyone can verify, and that cannot be quietly altered after the fact?

A **blockchain** solves this with three ideas:
1. **Cryptographic linking** — each record references the hash of the previous record. Altering any record changes its hash, which cascades and breaks every record that follows it.
2. **Proof-of-Work** — creating a new record requires burning real CPU time (finding a nonce that makes the record's hash start with enough zeros). This makes rewriting history expensive.
3. **Peer consensus** — every participant keeps a full copy. When peers disagree, they adopt the *longest valid chain* — the one that represents the most accumulated computational work.

### What This POC Models

This project demonstrates a minimal working blockchain network:

| Layer | Component | Role |
|---|---|---|
| **Mining Engine** | Rust service (port 9090) | Hashes blocks, runs Proof-of-Work, stores chain, signs transactions |
| **Node Coordinator** | Go service (port 8080) | Accepts transactions into a mempool, triggers mining, gossips blocks to peers, serves the REST API |
| **Observer UI** | React dashboard (port 3000) | Browse the chain, create wallets, submit transactions, monitor the network in real time |

### Why Three Languages?

This is not premature polyglot engineering — it is a deliberate mapping of workload to language strength:

- **Rust handles CPU-bound mining**: SHA-256 hashing loops run millions of times per second. Rust's zero-cost abstractions and Rayon parallelism extract maximum CPU without a garbage collector interrupting the work.
- **Go handles I/O-bound coordination**: P2P connections, WebSocket clients, and HTTP proxying are all goroutine-friendly. Go's lightweight concurrency model makes running hundreds of simultaneous connections trivial.
- **TypeScript handles the reactive UI**: Strong typing catches JSON contract mismatches at compile time, before they become runtime bugs. React's model maps naturally to blockchain events arriving over WebSocket.

---

## 2. Core Algorithms & Cryptography

### 2.1 SHA-256 Proof-of-Work

**The problem**: Anyone can create data instantly. We need to make creating a *valid block* take real work.

**The solution**: Require that the block's SHA-256 hash starts with `N` leading zero hex characters (the "difficulty target"). To find such a hash, the miner repeatedly changes a `nonce` field and rehashes until the result meets the target. There is no shortcut — you just try billions of nonces.

```
Block contents → SHA-256 → "00003a7f..." ← starts with 4 zeros? ✓ Done
                                           ← starts with 4 zeros? ✗ Increment nonce
```

**The hash input** (pipe-delimited for simplicity):

```
"{index}|{timestamp}|{previous_hash}|{transactions_json}|{nonce}"
```

At difficulty 4, the miner must find a hash starting with `"0000"`. Each extra zero makes mining roughly 16× harder (16 possible hex characters per position). This is why Bitcoin's difficulty adjusts — the network targets one block per 10 minutes regardless of total CPU power.

**Parallel search**: This POC uses Rayon to split the nonce space across all CPU cores. Each thread searches a 100,000-nonce chunk. An `AtomicBool` signals when any thread finds a winner so the others stop immediately.

### 2.2 Chain Linking & Immutability

Every block stores the **hash of the block before it** (`previous_hash`). This creates a linked chain where tampering is detectable:

```
Block 0 (genesis)          Block 1                    Block 2
┌──────────────────┐        ┌──────────────────┐        ┌──────────────────┐
│ index: 0         │        │ index: 1         │        │ index: 2         │
│ prev: 0000...000 │        │ prev: 00a3f2...  │←───── │ prev: 0091bb...  │
│ hash: 00a3f2...  │───────▶│ hash: 0091bb...  │        │ hash: 0003cc...  │
└──────────────────┘        └──────────────────┘        └──────────────────┘
```

If an attacker modifies any field in Block 1, its hash changes. Block 2's `previous_hash` no longer matches. Every subsequent block is invalid. To forge a block, the attacker must re-mine it and every block after it — faster than the honest network is adding new blocks. This is economically infeasible when the honest network is large.

### 2.3 Ed25519 Digital Signatures

Transactions need **authentication**: how does the network know the sender actually authorized the transfer?

Ed25519 is an elliptic-curve signature scheme:
1. A wallet generates a **keypair**: a 32-byte private key and a 32-byte public key.
2. The **public key** is the wallet's address — shareable with anyone.
3. The **private key** signs a transaction: `signature = Sign(private_key, transaction_data)`.
4. Anyone can verify: `Verify(public_key, transaction_data, signature) → true/false`.

The private key never leaves the user's machine. Even knowing the public key and signature, it is computationally infeasible to forge a valid signature for a different transaction.

In this POC, keys and signatures are hex-encoded strings for easy JSON transport:

```json
{
  "public_key": "a3b4c5d6...",   // 64 hex chars = 32 bytes
  "private_key": "1f2e3d4c..."   // 64 hex chars = 32 bytes
}
```

### 2.4 Nakamoto Longest-Chain Consensus

When two nodes disagree about the current chain (a "fork"), they apply one rule: **the longest valid chain wins**. "Longest" means the most blocks — the chain representing the most cumulative Proof-of-Work.

When a node receives a chain from a peer:
1. Is it longer than our current chain?
2. Is every block's hash valid and correctly linked?
3. Does every block's hash satisfy its stated difficulty?

If all three are yes, we replace our chain. This simple rule ensures eventual consistency across the network without a central coordinator.

### 2.5 Gossip Protocol

New blocks and transactions spread across the network via gossip:
- When a node mines a block, it sends a `new_block` message to all connected peers.
- Each peer validates the block, adds it to their chain if valid, then forwards it to *their* peers (excluding the sender).
- A `seenBlocks` map tracks recently-seen block hashes to prevent infinite re-broadcasting.

```
Node A mines Block 3
    │
    ├──▶ Node B (validates, adds, forwards)
    │        └──▶ Node C (validates, adds, no new peers to forward to)
    │
    └──▶ Node C (already seen from B, ignored)
```

---

## 3. System Architecture

### Communication Channels

```mermaid
graph TB
    Browser["🌐 Browser\n(port 3000)"]
    Dashboard["React Dashboard\n(Vite dev server)"]
    GoNode1["Go Node 1\n(port 8080 HTTP\nport 6000 TCP)"]
    GoNode2["Go Node 2\n(port 8081 HTTP\nport 6001 TCP)"]
    RustEngine["Rust Engine\n(port 9090)"]

    Browser -->|"HTTP GET/POST /api/*"| GoNode1
    GoNode1 -->|"WebSocket ws://\nnew_block, new_tx events"| Browser
    GoNode1 -->|"HTTP POST\n/blocks/mine\n/wallet/generate"| RustEngine
    GoNode2 -->|"HTTP POST"| RustEngine
    GoNode1 <-->|"TCP JSON\nnew_block, new_tx\nrequest_chain"| GoNode2
```

| Channel | Protocol | Direction | Purpose |
|---|---|---|---|
| REST API | HTTP/1.1 | Dashboard → Go | Submit transactions, trigger mining, fetch chain |
| Live events | WebSocket | Go → Dashboard | Push new blocks, transactions, mining status |
| Mining | HTTP/1.1 | Go → Rust (internal) | Delegate CPU work, chain validation, cryptography |
| P2P gossip | TCP (raw JSON) | Go ↔ Go | Propagate blocks and transactions across nodes |

### Why Not HTTP for P2P?

HTTP is request-response. P2P gossip is bidirectional — either peer can send a message at any time. Raw TCP with JSON framing allows both sides to initiate messages, making it a natural fit for the gossip protocol.

---

## 4. Software Architecture Per Service

### 4.1 Rust Mining Engine

**Location**: `rust-engine/`
**Port**: 9090 (HTTP, internal only)

#### Module Dependency Map

```
main.rs
  └── registers routes → api.rs
        ├── chain state  → chain.rs        (Arc<RwLock<Chain>>)
        │     └── models → models/block.rs (Block, SHA-256)
        │                  models/transaction.rs
        ├── mining       → miner.rs        (Rayon parallel PoW)
        └── cryptography → crypto.rs       (Ed25519 via ed25519-dalek)
```

#### Key Pattern: Shared Mutable State

Axum is async — multiple requests run concurrently on the same thread pool. The chain must be shared across all concurrent handler invocations without data races.

```rust
// chain.rs
pub type SharedChain = Arc<RwLock<Chain>>;
//                     ^^^  ^^^^^^^^^
//                     |    Allows multiple readers OR one exclusive writer
//                     Reference-counted so all handlers share one instance
```

Handlers receive the chain via Axum's `State` extractor:

```rust
// api.rs
pub async fn get_chain(State(chain): State<SharedChain>) -> Json<Value> {
    let chain = chain.read().unwrap();  // Read lock — multiple concurrent readers OK
    Json(json!({ "blocks": chain.blocks, "length": chain.blocks.len() }))
}
```

Mining uses a write lock only *after* the CPU-intensive PoW is done, keeping the lock held for microseconds instead of seconds:

```rust
pub async fn mine_block_handler(State(chain): State<SharedChain>, ...) {
    // 1. Read tip hash (brief read lock)
    let (previous_hash, next_index) = {
        let chain = chain.read().unwrap();
        // ... lock released here
    };

    // 2. Mine in a blocking thread (NO lock held during PoW)
    let block = task::spawn_blocking(move || mine_block(...)).await?;

    // 3. Append mined block (brief write lock)
    {
        let mut chain = chain.write().unwrap();
        chain.add_block(block.clone())?;
        // lock released here
    }
}
```

#### Key Pattern: Parallel Mining with Rayon

The nonce space (0 to u64::MAX) is divided into 100,000-nonce chunks. Rayon's work-stealing thread pool searches chunks in parallel. An `AtomicBool` signals when a valid nonce is found so all other threads stop:

```rust
// miner.rs
let found = Arc::new(AtomicBool::new(false));

(0u64..)
    .map(|chunk_idx| chunk_idx * CHUNK_SIZE)
    .find_map(|chunk_start| {
        let chunk_range: Vec<u64> = (chunk_start..chunk_end).collect();

        // Rayon spawns threads for this chunk in parallel
        let winner = chunk_range.par_iter().find_map_any(|&nonce| {
            if found.load(Ordering::Relaxed) { return None; } // Early exit
            let mut block = template.clone();
            block.nonce = nonce;
            block.hash = block.calculate_hash();
            if block.hash.starts_with(&target) {
                found.store(true, Ordering::Relaxed);
                Some(block)
            } else {
                None
            }
        });
        winner.map(Some)
    })
```

#### Error Handling

Custom errors via `thiserror` convert automatically to HTTP responses:

```rust
// error.rs
#[derive(thiserror::Error, Debug)]
pub enum AppError {
    #[error("Invalid block: {0}")] InvalidBlock(String),
    #[error("Cryptography error: {0}")] CryptoError(String),
    // ...
}
impl IntoResponse for AppError { /* converts to JSON { "error": "..." } */ }
```

---

### 4.2 Go Node Coordinator

**Location**: `go-node/`
**Ports**: 8080 (HTTP), 6000 (TCP P2P)

#### Package Dependency Map

```
main.go
  ├── engine/client.go      → HTTP wrapper around Rust engine
  ├── mempool/pool.go       → Thread-safe pending transaction pool
  ├── api/
  │   ├── handlers.go       → HTTP handler functions
  │   ├── router.go         → URL routing + CORS middleware
  │   └── websocket.go      → WebSocket hub (fan-out to all clients)
  ├── p2p/
  │   ├── peer.go           → Single TCP connection wrapper
  │   ├── server.go         → TCP accept loop
  │   └── gossip.go         → Message routing + broadcast logic
  └── consensus/
      └── longest_chain.go  → Chain replacement evaluation
```

#### Key Pattern: WebSocket Hub (No Mutex on Client Map)

The hub manages all connected WebSocket clients. Instead of protecting the client map with a mutex (which would require locking on every broadcast), a single goroutine *owns* the map. All mutations go through channels:

```go
// websocket.go
type Hub struct {
    clients    map[*Client]bool  // Owned exclusively by Hub.Run()
    broadcast  chan []byte        // Send a message to all clients
    register   chan *Client       // Add a new client
    unregister chan *Client       // Remove a disconnected client
}

func (h *Hub) Run() {
    for {
        select {
        case client := <-h.register:
            h.clients[client] = true    // Safe: only this goroutine touches the map
        case client := <-h.unregister:
            delete(h.clients, client)
        case message := <-h.broadcast:
            for client := range h.clients {
                client.send <- message  // Non-blocking: drop slow clients
            }
        }
    }
}
```

Any goroutine can call `hub.Broadcast("new_block", block)` from any goroutine safely — it just puts a message on the channel.

#### Key Pattern: Goroutine-Per-Peer

Each TCP peer connection gets its own goroutine pair:
- **readPump**: Blocks on `decoder.Decode()`, routes each message to `HandleMessage()`
- **writePump**: Drains the peer's send channel, writes to TCP, sends periodic pings

```go
// server.go
go func(p *Peer) {
    p.ReadLoop(gossipManager.HandleMessage)  // blocks until disconnect
    gossipManager.RemovePeer(p)
}(peer)
```

Because each connection has its own goroutine, one slow or broken peer never blocks others. Go's goroutines are cheap (2KB stack, grows as needed) so running hundreds is fine.

#### Key Pattern: Gossip Deduplication

Without deduplication, a network of 3 nodes (A-B, B-C, A-C) would loop forever:

```
A mines block → sends to B and C
B receives from A → sends to C  (C already has it from A — IGNORE)
C receives from A → sends to B  (B already has it from A — IGNORE)
```

The `GossipManager` tracks recently-seen block hashes. The map is pruned when it exceeds 100 entries (simple, not LRU, sufficient for a POC):

```go
// gossip.go
if _, seen := g.seenBlocks[block.Hash]; seen {
    return  // Already processed — skip
}
g.seenBlocks[block.Hash] = time.Now()
```

---

### 4.3 TypeScript Dashboard

**Location**: `dashboard/`
**Port**: 3000

#### Component Tree

```
App.tsx (three-column layout)
  ├── ChainExplorer.tsx      ← Left panel (40%)
  │   └── BlockCard.tsx      ← One card per block, click to expand
  ├── TransactionPanel.tsx   ← Center panel (30%)
  │   └── wallet + tx form + mempool list
  └── NetworkMonitor.tsx     ← Right panel (30%)
      └── MiningButton.tsx   ← Spinner + result feedback
```

#### Custom Hooks

**`useChain`** — fetches the chain and re-fetches on demand:

```typescript
// hooks/useChain.ts
export function useChain() {
  const [blocks, setBlocks] = useState<Block[]>([]);
  const fetch = useCallback(async () => {
    const data = await getChain();
    setBlocks([...data.blocks].reverse()); // newest first
  }, []);

  useEffect(() => {
    fetch();
    const interval = setInterval(fetch, 5000); // baseline poll
    return () => clearInterval(interval);
  }, [fetch]);

  return { blocks, refetch: fetch }; // refetch() called on new_block WS event
}
```

**`useWebSocket`** — connects and auto-reconnects with exponential backoff:

```typescript
// hooks/useWebSocket.ts
// Reconnect delays: 1s → 2s → 4s → 8s → ... → 30s max
const reconnect = () => {
  reconnectTimeoutRef.current = setTimeout(() => {
    reconnectDelayRef.current = Math.min(reconnectDelayRef.current * 2, 30000);
    connect();
  }, reconnectDelayRef.current);
};
```

#### Vite Proxy (Dev/Prod Parity)

In development, Vite proxies `/api/*` to the Go node so there are no CORS issues. In production (Docker), nginx does the same proxying. The React code uses only relative `/api/` URLs and works in both environments without changes.

```typescript
// vite.config.ts
server: {
  proxy: {
    '/api': {
      target: 'http://localhost:8080',
      ws: true,  // Also proxy WebSocket connections
    }
  }
}
```

---

## 5. Data Flow Walkthroughs

### 5.1 Mining a Block

```
User clicks "Mine Block" in the dashboard

1. Dashboard         → POST /api/mine
2. Go Handler        → pool.GetAll()           (snapshot pending transactions)
3. Go Handler        → engine.GetChain()       (get current difficulty)
4. Go Handler        → engine.MineBlock(txns, difficulty)
5. Rust Engine       → reads chain tip hash
6. Rust Engine       → spawn_blocking(mine_block)
                          Rayon workers search nonce space...
                          nonce 847,392 → hash "00003a7f..." ✓ Difficulty met!
7. Rust Engine       → chain.add_block(block)  (append to local chain)
8. Rust Engine       → return block JSON to Go
9. Go Handler        → pool.Remove(minedTxIDs) (clear mined transactions)
10. Go Handler       → hub.Broadcast("mining_complete", { block_index, duration_ms })
11. Go Handler       → hub.Broadcast("new_block", block)
12. Go Handler       → gossip.BroadcastBlock(block, nil)  (send to all peers)
13. Dashboard WS     ← receives "new_block" event
14. useChain.refetch()  → GET /api/chain
15. ChainExplorer    re-renders with new block at top
```

### 5.2 Submitting a Transaction

```
User fills "Send Transaction" form: { to: "a3b4...", amount: 5.0 }

1. Dashboard         → POST /api/transactions { from, to, amount, signature }
2. Go Handler        → validates: from/to not empty, amount > 0, signature present
3. Go Handler        → pool.Add(tx)            (mempool deduplicates by ID)
4. Go Handler        → hub.Broadcast("new_tx", tx)
5. Dashboard WS      ← receives "new_tx"
6. TransactionPanel  refetches mempool → transaction appears in the list
7. (later) gossip    → BroadcastTransaction(tx) to all connected peers
8. Peer nodes        add tx to their own mempool
```

### 5.3 P2P Chain Sync (Node Joining)

```
Node 2 starts with SEED_PEERS=localhost:6000

1. Node 2            → TCP dial to Node 1:6000
2. Node 2            → Send { type: "request_chain", payload: {} }
3. Node 1            → reads chain from Rust engine
4. Node 1            → Send { type: "respond_chain", payload: { blocks: [...] } }
5. Node 2            → handleRespondChain(blocks)
6. Node 2            → engine.ReplaceChain(blocks)
7. Rust Engine       → is incoming longer? is it valid?
                          Yes → replace local chain
8. Node 2 is now synced with Node 1's chain

Later: Node 1 mines Block 5
9. Node 1            → TCP send { type: "new_block", payload: Block5 } to Node 2
10. Node 2           → validates block via Rust engine
11. Node 2           → if valid: append to chain, broadcast to its other peers
12. Node 2           → hub.Broadcast("new_block", Block5) → dashboard updates
```

---

## 6. JSON Data Contracts

All three services must agree on these exact JSON shapes. The snake_case field names come from Rust's serde defaults and are matched by Go's struct tags and TypeScript's interfaces.

### Block

```json
{
  "index": 1,
  "timestamp": 1700000000,
  "transactions": [],
  "previous_hash": "00003a7f8b2c1d...",
  "hash": "0000c4e91f3a...",
  "nonce": 847392,
  "difficulty": 4
}
```

### Transaction

```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "from": "a3b4c5d6e7f8...",
  "to": "1f2e3d4c5b6a...",
  "amount": 5.0,
  "signature": "7a8b9c0d1e2f...",
  "timestamp": 1700000001
}
```

### Wallet

```json
{
  "public_key": "a3b4c5d6e7f8...",
  "private_key": "1f2e3d4c5b6a..."
}
```

### WebSocket Events (Go → Dashboard)

```json
{ "type": "new_block",       "data": { /* Block */ } }
{ "type": "new_tx",          "data": { /* Transaction */ } }
{ "type": "mining_started",  "data": {} }
{ "type": "mining_complete", "data": { "block_index": 5, "duration_ms": 2340 } }
{ "type": "peer_update",     "data": { "peers": ["addr1", "addr2"] } }
```

### P2P Messages (Go ↔ Go over TCP)

```json
{ "type": "new_block",      "payload": { /* Block */ } }
{ "type": "new_tx",         "payload": { /* Transaction */ } }
{ "type": "request_chain",  "payload": {} }
{ "type": "respond_chain",  "payload": { "blocks": [ /* ... */ ] } }
{ "type": "ping",           "payload": {} }
```

---

## 7. API Reference

### Rust Engine — Internal API (port 9090)

Only called by the Go node. Not exposed to the frontend.

| Method | Path | Body | Response | Description |
|---|---|---|---|---|
| `GET` | `/chain` | — | `{ blocks, length, difficulty }` | Full blockchain |
| `GET` | `/chain/length` | — | `{ length, tip_hash }` | Quick length check |
| `POST` | `/chain/validate` | `{ blocks }` | `{ valid, error? }` | Validate external chain |
| `POST` | `/chain/replace` | `{ blocks }` | `{ replaced, length }` | Replace if longer + valid |
| `POST` | `/blocks/mine` | `{ transactions, difficulty }` | `Block` | Run PoW and return mined block |
| `POST` | `/blocks/validate` | `Block` | `{ valid, error? }` | Check single block integrity |
| `POST` | `/wallet/generate` | — | `{ public_key, private_key }` | New Ed25519 keypair |
| `POST` | `/wallet/sign` | `{ private_key, message }` | `{ signature }` | Sign a message |
| `POST` | `/wallet/verify` | `{ public_key, message, signature }` | `{ valid }` | Verify a signature |

### Go Node — Public API (port 8080)

Called by the dashboard frontend.

| Method | Path | Body | Response | Description |
|---|---|---|---|---|
| `GET` | `/api/chain` | — | `{ blocks, length, difficulty }` | Proxy from Rust |
| `GET` | `/api/chain/stats` | — | `{ length, tip_hash, difficulty, hashrate, is_mining }` | Chain summary |
| `POST` | `/api/transactions` | `{ from, to, amount, signature }` | `{ id, status }` | Add to mempool |
| `GET` | `/api/mempool` | — | `{ transactions, count }` | Pending transactions |
| `POST` | `/api/mine` | — | `Block` | Mine with current mempool |
| `POST` | `/api/wallet/new` | — | `{ public_key, private_key }` | Proxy to Rust |
| `GET` | `/api/peers` | — | `{ peers: [{ address, connected_at }] }` | Connected P2P peers |
| `GET` | `/api/ws` | — | WebSocket upgrade | Live event stream |

---

## 8. Why This Tech Stack?

### Rust for the Mining Engine

Proof-of-Work is pure CPU computation — SHA-256 hashed millions of times per second. Three Rust properties make it the right choice:

1. **No garbage collector**: GC pauses would randomly stall the mining loop. Rust's ownership model provides memory safety without a runtime, so CPU time goes to hashing, not pausing.
2. **Zero-cost abstractions**: Rayon's parallel iterators compile to native thread-pool code. There is no interpreter overhead.
3. **`async` for the HTTP layer**: Axum uses Tokio's async runtime. The HTTP server stays responsive while `spawn_blocking` runs mining on a separate thread pool — they do not interfere.

### Go for the Node Coordinator

The node's work is I/O-bound: wait for the Rust engine to respond, accept TCP connections, read from WebSocket clients. Go's model fits perfectly:

1. **Goroutines are cheap**: Each TCP peer gets its own goroutine. Starting 1,000 goroutines costs about 2MB of memory. The equivalent in threads would cost gigabytes.
2. **Channels eliminate most locking**: The WebSocket hub owns its client map in one goroutine and communicates via channels. No mutexes, no deadlocks on the hot path.
3. **`net/http` and `net` stdlib are battle-tested**: No external HTTP framework needed. The standard library handles HTTP routing, TCP accepting, and JSON encoding.

### TypeScript for the Dashboard

1. **Type safety across service boundaries**: The `types/index.ts` file defines exactly what the Go API returns. If the API changes and `types.ts` is not updated, TypeScript catches it at compile time — before deployment.
2. **React's reactivity matches blockchain events**: WebSocket events arrive and need to update specific parts of the UI. React's state model handles this naturally without manual DOM manipulation.
3. **Vite for fast iteration**: Hot module replacement means UI changes appear in the browser in under 100ms during development. The proxy configuration means you never touch CORS during development.

### In-Memory Only

No PostgreSQL, no Redis, no file system. The chain lives in `Arc<RwLock<Chain>>` in Rust and resets on restart. This is intentional — it removes an entire category of complexity (database schemas, migrations, connection pools, ORMs) so you can focus on the blockchain protocol itself.

---

## 9. Project Structure

```
blockchain-poc/
│
├── CLAUDE.md                    # Project specification for AI assistants
├── Makefile                     # Dev shortcuts: make dev, make test, make docker-up
├── docker-compose.yml           # 4-service Docker setup
│
├── rust-engine/                 # Rust mining engine (port 9090)
│   ├── Cargo.toml               # Dependencies: axum, sha2, ed25519-dalek, rayon
│   └── src/
│       ├── main.rs              # Axum server, route registration, state injection
│       ├── api.rs               # All HTTP handlers (thin — delegates to modules below)
│       ├── chain.rs             # Chain struct, SharedChain type alias, validation
│       ├── miner.rs             # Parallel PoW (Rayon) + single-threaded reference
│       ├── crypto.rs            # Ed25519 generate/sign/verify
│       ├── error.rs             # AppError enum, IntoResponse impl
│       └── models/
│           ├── mod.rs           # Re-exports Block and Transaction
│           ├── block.rs         # Block struct, calculate_hash(), genesis_block()
│           └── transaction.rs   # Transaction struct
│
├── go-node/                     # Go node coordinator (port 8080 HTTP, 6000 TCP)
│   ├── go.mod                   # Module: blockchain-poc/go-node
│   ├── main.go                  # Wires all services, starts goroutines
│   ├── types/
│   │   └── types.go             # Structs matching Rust JSON: Block, Transaction, etc.
│   ├── engine/
│   │   └── client.go            # HTTP client wrapper for all Rust engine calls
│   ├── mempool/
│   │   └── pool.go              # Thread-safe tx pool (sync.RWMutex)
│   ├── api/
│   │   ├── handlers.go          # HTTP handler functions
│   │   ├── router.go            # URL routing + CORS middleware
│   │   └── websocket.go         # Hub pattern: fan-out to all WebSocket clients
│   ├── p2p/
│   │   ├── peer.go              # TCP connection wrapper, Send/ReadLoop
│   │   ├── server.go            # TCP accept loop → creates Peer per connection
│   │   └── gossip.go            # GossipManager: routes messages, deduplication
│   └── consensus/
│       └── longest_chain.go     # EvaluateChain: compare, validate, replace
│
└── dashboard/                   # React + TypeScript dashboard (port 3000)
    ├── package.json
    ├── vite.config.ts           # Vite config: Tailwind plugin + /api proxy
    ├── nginx.conf               # Production nginx: SPA routing + /api proxy
    ├── Dockerfile               # Multi-stage: Node build → nginx serve
    └── src/
        ├── App.tsx              # Three-panel layout
        ├── main.tsx             # React root
        ├── index.css            # Tailwind import + scrollbar styling
        ├── types/
        │   └── index.ts         # TypeScript interfaces for all data shapes
        ├── api/
        │   └── client.ts        # Typed fetch wrapper for all Go API endpoints
        ├── hooks/
        │   ├── useChain.ts      # Fetch + poll chain; exposes refetch()
        │   └── useWebSocket.ts  # Auto-reconnect WS with exponential backoff
        └── components/
            ├── BlockCard.tsx    # Collapsible block: summary + full detail
            ├── ChainExplorer.tsx # Left panel: newest-first block list
            ├── TransactionPanel.tsx # Center: wallet, send form, mempool
            ├── NetworkMonitor.tsx   # Right: stats, mining, peers
            └── MiningButton.tsx     # Button with spinner + result display
```

---

## 10. Prerequisites

| Tool | Minimum Version | Install |
|---|---|---|
| Rust + Cargo | 1.75 | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh` |
| Go | 1.21 | [go.dev/dl](https://go.dev/dl/) |
| Node.js + npm | 20 | [nodejs.org](https://nodejs.org/) |
| Docker + Compose | any recent | [docs.docker.com](https://docs.docker.com/get-docker/) (optional) |

Verify your installs:

```bash
cargo --version   # cargo 1.75.0+
go version        # go1.21.0+
node --version    # v20.0.0+
docker --version  # optional
```

---

## 11. Getting Started

### Option A: Local Development (Recommended for Learning)

Open three terminal windows:

```bash
# Terminal 1 — Rust engine
cd rust-engine
RUST_LOG=info cargo run

# Terminal 2 — Go node
cd go-node
go run .

# Terminal 3 — Dashboard
cd dashboard
npm install   # first time only
npm run dev
```

Or with the Makefile (runs all three in parallel):

```bash
make dev
```

Open your browser at **http://localhost:3000**.

---

### Option B: Two-Node P2P Test

See blocks gossip between nodes in real time.

```bash
# Terminal 1 — Rust engine (shared by both Go nodes)
cd rust-engine && RUST_LOG=info cargo run

# Terminal 2 — Go node 1 (primary)
cd go-node && P2P_PORT=6000 API_PORT=8080 go run .

# Terminal 3 — Go node 2 (seeds from node 1)
cd go-node && P2P_PORT=6001 API_PORT=8081 SEED_PEERS=localhost:6000 go run .

# Terminal 4 — Dashboard (connected to node 1)
cd dashboard && npm run dev
```

Mine on node 1. Watch the block appear in node 2:

```bash
# Mine on node 1
curl -X POST http://localhost:8080/api/mine

# Check node 2 received it
curl http://localhost:8081/api/chain | python3 -m json.tool
```

---

### Option C: Docker Compose

Builds and starts all four services (rust-engine + 2 Go nodes + dashboard):

```bash
docker-compose up --build
```

Services become available at:
- Dashboard: http://localhost:3000
- Go node 1 API: http://localhost:8080
- Go node 2 API: http://localhost:8081
- Rust engine: http://localhost:9090 (internal, but accessible for debugging)

Stop everything: `docker-compose down`

---

## 12. Step-by-Step Walkthrough

Once all services are running, open **http://localhost:3000** and follow these steps:

**Step 1: Observe the Genesis Block**

The Chain Explorer (left panel) shows Block #0 — the genesis block. Every blockchain starts with a hand-crafted first block that has no predecessor (its `previous_hash` is 64 zeros). Click it to expand and see its hash and nonce.

**Step 2: Create a Wallet**

In the Transaction Panel (center), click **"Create Wallet"**. The Rust engine generates an Ed25519 keypair. Your public key is your "address" — share it freely. Your private key signs your transactions — keep it secret (in a real system, never send it to a server).

**Step 3: Submit a Transaction**

Paste any public key into the "Recipient" field (use your own public key to send to yourself for testing), enter an amount, and click **"Submit Transaction"**. The transaction appears in the Mempool section below the form. It is pending — not yet recorded on the chain.

**Step 4: Mine a Block**

In the Network Monitor (right panel), click **"Mine Block"**. The spinner appears while the Rust engine runs Proof-of-Work. After a few seconds (depending on difficulty), the new block appears at the top of the Chain Explorer. Your transaction is now permanently recorded.

**Step 5: Verify Immutability**

Click Block #1 to expand it. Note the hash starts with `0000` (difficulty 4). Click Block #2 (after mining again) and see its `previous_hash` exactly matches Block #1's `hash`. Change one character anywhere in the chain — every block after it becomes invalid. This is the core security property of a blockchain.

---

## 13. Running Tests

### Rust (9 unit tests)

```bash
cd rust-engine
cargo test
```

Tests cover:
- `hash_is_deterministic` — same block always produces same hash
- `tampered_block_fails_validation` — modifying a field invalidates the hash
- `chain_starts_with_genesis` — new chain always has exactly one block
- `chain_is_valid_after_mining` — mined block passes full chain validation
- `chain_rejects_tampered_block` — add_block rejects tampered blocks
- `mined_block_meets_difficulty` — PoW produces hash with correct leading zeros
- `parallel_and_single_threaded_produce_valid_blocks` — both mining modes work
- `sign_and_verify_round_trip` — Ed25519: sign then verify succeeds
- `wrong_message_fails_verification` — Ed25519: different message fails verify

### Go (mempool unit tests)

```bash
cd go-node
go test ./...
```

Tests cover: `TestAdd`, `TestAddDeduplication`, `TestGetAll`, `TestRemove`, `TestClear`

### Run Everything

```bash
make test
```

---

## 14. Environment Variables

### Rust Engine

| Variable | Default | Description |
|---|---|---|
| `PORT` | `9090` | HTTP server port |
| `INITIAL_DIFFICULTY` | `4` | Number of leading zero hex chars required in block hash |
| `RUST_LOG` | `info` | Log level (`trace`, `debug`, `info`, `warn`, `error`) |

### Go Node

| Variable | Default | Description |
|---|---|---|
| `API_PORT` | `8080` | Public HTTP port for the REST API |
| `P2P_PORT` | `6000` | TCP port for peer-to-peer gossip |
| `RUST_ENGINE_URL` | `http://localhost:9090` | Base URL of the Rust mining engine |
| `SEED_PEERS` | _(empty)_ | Comma-separated peer addresses to connect to on startup (e.g., `node1:6000,node2:6000`) |

### Dashboard

| Variable | Default | Description |
|---|---|---|
| `VITE_API_URL` | `/api` (proxied) | Go node API base URL. Set in production if not co-hosted. |

---

## 15. Known Limitations

This is a Proof-of-Concept for learning. Here is what is simplified or omitted:

| Limitation | Description |
|---|---|
| **Shared Rust engine** | Both Go nodes call the same Rust engine. In production, each node would own its engine instance for true independence. |
| **Signature not enforced** | Transactions are accepted with a placeholder signature. The Rust `crypto::verify()` function exists but is not wired into the acceptance flow. |
| **No persistence** | The chain lives in memory. Restarting any service resets its state. |
| **No difficulty adjustment** | Difficulty is fixed at startup via `INITIAL_DIFFICULTY`. Bitcoin adjusts every 2016 blocks. |
| **No UTXO / balance tracking** | Anyone can send any amount from any address. There is no double-spend prevention beyond duplicate transaction IDs. |
| **No peer discovery** | Peers must be explicitly listed in `SEED_PEERS`. Real networks use DNS seeds or distributed hash tables. |
| **Nonce is u64** | At difficulty 6+, a 64-bit nonce could theoretically exhaust. Production blockchains also vary the timestamp. |

---

## 16. Learning Resources

### Foundational Concepts

- [Bitcoin: A Peer-to-Peer Electronic Cash System](https://bitcoin.org/bitcoin.pdf) — Satoshi Nakamoto's original 9-page paper. Still the clearest explanation of Nakamoto consensus, Proof-of-Work, and chain structure.
- [Anders Brownworth's Blockchain Demo](https://andersbrownworth.com/blockchain/) — Interactive visualizer showing exactly how hashing, blocks, and chains work. Run it alongside this project.

### Cryptography

- [SHA-256 step-by-step](https://sha256algorithm.com/) — Visualize the SHA-256 algorithm operating on real data.
- [Ed25519 and digital signatures](https://ed25519.cr.yp.to/) — The research paper behind the signature algorithm used here.

### Rust

- [The Rust Programming Language (The Book)](https://doc.rust-lang.org/book/) — Official Rust tutorial, covers ownership, borrowing, and concurrency.
- [Tokio tutorial](https://tokio.rs/tokio/tutorial) — Async/await in Rust with the runtime powering this project.
- [Axum documentation](https://docs.rs/axum/) — The web framework used for the Rust engine.
- [Rayon documentation](https://docs.rs/rayon/) — Data parallelism library used for parallel mining.

### Go

- [A Tour of Go](https://go.dev/tour/) — Official interactive Go tutorial.
- [Go by Example: Goroutines](https://gobyexample.com/goroutines) — Concurrency patterns used throughout the Go node.

### TypeScript / React

- [React hooks reference](https://react.dev/reference/react) — `useState`, `useEffect`, `useCallback` are used extensively.
- [TypeScript handbook](https://www.typescriptlang.org/docs/handbook/intro.html) — The type system that makes the API contracts safe.

---

*Built as a learning project — clarity over cleverness. Every file starts with a comment explaining its purpose. Read the source.*
