// components/TransactionPanel.tsx — Center panel: wallet creation and transaction submission.
//
// Lets users:
//   1. Generate a new Ed25519 wallet (public/private key)
//   2. Submit a transaction to the mempool (to, amount; signed client-side in a real system)
//   3. View the current mempool contents
//
// Note: In this POC, the signature field is filled with a placeholder.
// A production system would sign the transaction with the private key before submitting.

import { useState, useEffect, useCallback } from 'react';
import { createWallet, submitTransaction, getMempool } from '../api/client';
import { useWebSocket } from '../hooks/useWebSocket';
import { BalanceViewer } from './BalanceViewer';
import type { Wallet, Transaction, WebSocketEvent } from '../types';

interface TransactionPanelProps {
  onWalletCreated?: (address: string) => void;
}

export function TransactionPanel({ onWalletCreated }: TransactionPanelProps) {
  const [wallet, setWallet] = useState<Wallet | null>(null);
  const [walletLoading, setWalletLoading] = useState(false);

  const [toAddress, setToAddress] = useState('');
  const [amount, setAmount] = useState('');
  const [txLoading, setTxLoading] = useState(false);
  const [txStatus, setTxStatus] = useState<string | null>(null);

  const [mempool, setMempool] = useState<Transaction[]>([]);

  const fetchMempool = useCallback(async () => {
    try {
      const data = await getMempool();
      setMempool(data.transactions ?? []);
    } catch {
      // Silently ignore — mempool display is non-critical
    }
  }, []);

  // Poll mempool every 5 seconds
  useEffect(() => {
    fetchMempool();
    const interval = setInterval(fetchMempool, 5000);
    return () => clearInterval(interval);
  }, [fetchMempool]);

  // Refresh mempool instantly on new_tx event
  useWebSocket({
    onMessage: (event: WebSocketEvent) => {
      if (event.type === 'new_tx' || event.type === 'new_block') {
        fetchMempool();
      }
    },
  });

  const handleCreateWallet = async () => {
    setWalletLoading(true);
    try {
      const w = await createWallet();
      setWallet(w);
      onWalletCreated?.(w.public_key);
    } catch (e) {
      alert(`Failed to create wallet: ${e instanceof Error ? e.message : 'unknown error'}`);
    } finally {
      setWalletLoading(false);
    }
  };

  const handleSendTransaction = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!wallet) {
      alert('Create a wallet first');
      return;
    }
    if (!toAddress || !amount) return;

    setTxLoading(true);
    setTxStatus(null);
    try {
      // In a real system, you'd sign the transaction with the private key here.
      // For this POC, we submit with a placeholder signature so the flow works end-to-end.
      const result = await submitTransaction({
        from: wallet.public_key,
        to: toAddress,
        amount: parseFloat(amount),
        signature: 'poc-placeholder-signature',
      });
      setTxStatus(`Transaction ${result.id} accepted`);
      setToAddress('');
      setAmount('');
      fetchMempool();
    } catch (e) {
      setTxStatus(`Error: ${e instanceof Error ? e.message : 'unknown'}`);
    } finally {
      setTxLoading(false);
    }
  };

  return (
    <div className="flex flex-col h-full space-y-4">
      <h2 className="text-lg font-semibold text-slate-200">Transactions</h2>

      {/* Wallet Section */}
      <div className="bg-slate-800 rounded-lg p-4 space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-medium text-slate-300">Wallet</h3>
          <button
            onClick={handleCreateWallet}
            disabled={walletLoading}
            className="text-xs bg-blue-600 hover:bg-blue-500 disabled:bg-slate-600 text-white px-3 py-1.5 rounded transition-colors"
          >
            {walletLoading ? 'Generating...' : 'Create Wallet'}
          </button>
        </div>

        {wallet && (
          <div className="space-y-2 text-xs font-mono">
            <div>
              <div className="text-slate-500 mb-1">Public Key</div>
              <div className="text-emerald-400 break-all bg-slate-900 p-2 rounded">
                {wallet.public_key}
              </div>
            </div>
            <div>
              <div className="text-slate-500 mb-1">Private Key <span className="text-red-400">(keep secret!)</span></div>
              <div className="text-red-300 break-all bg-slate-900 p-2 rounded">
                {wallet.private_key}
              </div>
            </div>
          </div>
        )}

        {wallet && <BalanceViewer address={wallet.public_key} />}

        {!wallet && (
          <p className="text-slate-500 text-xs">No wallet yet. Click "Create Wallet" to generate a keypair.</p>
        )}
      </div>

      {/* Send Transaction Form */}
      <div className="bg-slate-800 rounded-lg p-4">
        <h3 className="text-sm font-medium text-slate-300 mb-3">Send Transaction</h3>
        <form onSubmit={handleSendTransaction} className="space-y-3">
          <div>
            <label className="text-xs text-slate-400 block mb-1">Recipient Public Key</label>
            <input
              type="text"
              value={toAddress}
              onChange={(e) => setToAddress(e.target.value)}
              placeholder="hex-encoded public key..."
              className="w-full bg-slate-700 text-slate-200 text-xs font-mono px-3 py-2 rounded border border-slate-600 focus:border-blue-500 focus:outline-none"
            />
          </div>
          <div>
            <label className="text-xs text-slate-400 block mb-1">Amount</label>
            <input
              type="number"
              value={amount}
              onChange={(e) => setAmount(e.target.value)}
              placeholder="0.0"
              min="0.01"
              step="0.01"
              className="w-full bg-slate-700 text-slate-200 text-sm px-3 py-2 rounded border border-slate-600 focus:border-blue-500 focus:outline-none"
            />
          </div>
          <button
            type="submit"
            disabled={txLoading || !wallet}
            className="w-full bg-blue-600 hover:bg-blue-500 disabled:bg-slate-600 text-white text-sm py-2 rounded transition-colors"
          >
            {txLoading ? 'Submitting...' : 'Submit Transaction'}
          </button>
          {txStatus && (
            <p className={`text-xs ${txStatus.startsWith('Error') ? 'text-red-400' : 'text-emerald-400'}`}>
              {txStatus}
            </p>
          )}
        </form>
      </div>

      {/* Mempool */}
      <div className="flex-1 bg-slate-800 rounded-lg p-4 overflow-hidden flex flex-col">
        <h3 className="text-sm font-medium text-slate-300 mb-3">
          Mempool <span className="text-slate-500">({mempool.length} pending)</span>
        </h3>
        <div className="flex-1 overflow-y-auto space-y-2">
          {mempool.length === 0 ? (
            <p className="text-slate-500 text-xs italic">No pending transactions</p>
          ) : (
            mempool.map((tx) => (
              <div key={tx.id} className="bg-slate-700/50 rounded p-2 text-xs font-mono">
                <div className="text-slate-400 mb-1">{tx.id.slice(0, 20)}...</div>
                <div className="flex justify-between text-slate-300">
                  <span>{tx.from.slice(0, 12)}...</span>
                  <span className="text-emerald-400">{tx.amount}</span>
                  <span>{tx.to.slice(0, 12)}...</span>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
