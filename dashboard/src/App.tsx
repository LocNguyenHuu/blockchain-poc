// App.tsx — Root layout for the blockchain dashboard.
//
// Three-panel layout with a tabbed center panel:
//   Left   (40%) — Chain Explorer: browsable list of all blocks
//   Center (30%) — Tabbed: [Transactions] [Contracts]
//   Right  (30%) — Network Monitor: peers, stats, mining button
//
// The active wallet address is lifted to this level so both the
// TransactionPanel and ContractPanel can use it.

import { useState } from 'react';
import { ChainExplorer } from './components/ChainExplorer';
import { TransactionPanel } from './components/TransactionPanel';
import { ContractPanel } from './components/ContractPanel';
import { NetworkMonitor } from './components/NetworkMonitor';

type CenterTab = 'transactions' | 'contracts';

function App() {
  const [activeTab, setActiveTab] = useState<CenterTab>('transactions');
  const [walletAddress, setWalletAddress] = useState<string | null>(null);

  return (
    <div className="min-h-screen bg-slate-900 text-slate-100 flex flex-col">
      {/* Header */}
      <header className="border-b border-slate-700 px-6 py-4">
        <div className="flex items-center gap-3">
          <span className="text-xl">⛓</span>
          <h1 className="text-lg font-bold text-slate-100">Blockchain POC</h1>
          <span className="text-slate-500 text-sm">Rust + Go + TypeScript</span>
        </div>
      </header>

      {/* Three-panel body */}
      <main className="flex-1 flex overflow-hidden p-4 gap-4">
        {/* Left: Chain Explorer */}
        <div className="w-2/5 overflow-hidden">
          <ChainExplorer />
        </div>

        {/* Center: Tabbed Panel */}
        <div className="w-[30%] overflow-hidden flex flex-col">
          {/* Tab buttons */}
          <div className="flex mb-3 bg-slate-800 rounded-lg p-1">
            <button
              onClick={() => setActiveTab('transactions')}
              className={`flex-1 text-sm py-1.5 rounded-md transition-colors ${
                activeTab === 'transactions'
                  ? 'bg-slate-700 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              Transactions
            </button>
            <button
              onClick={() => setActiveTab('contracts')}
              className={`flex-1 text-sm py-1.5 rounded-md transition-colors ${
                activeTab === 'contracts'
                  ? 'bg-slate-700 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              Contracts
            </button>
          </div>

          {/* Tab content */}
          <div className="flex-1 overflow-hidden">
            {activeTab === 'transactions' ? (
              <TransactionPanel onWalletCreated={setWalletAddress} />
            ) : (
              <ContractPanel walletAddress={walletAddress} />
            )}
          </div>
        </div>

        {/* Right: Network Monitor */}
        <div className="w-[30%] overflow-hidden">
          <NetworkMonitor />
        </div>
      </main>
    </div>
  );
}

export default App;
