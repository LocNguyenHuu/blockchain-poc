// mempool/pool_test.go — Unit tests for the transaction pool.

package mempool

import (
	"testing"

	"blockchain-poc/go-node/types"
)

func makeTx(id string) types.Transaction {
	return types.Transaction{ID: id, From: "alice", To: "bob", Amount: 1.0}
}

func TestAdd(t *testing.T) {
	p := NewPool()
	p.Add(makeTx("tx1"))
	if p.Count() != 1 {
		t.Fatalf("expected 1 tx, got %d", p.Count())
	}
}

func TestAddDeduplication(t *testing.T) {
	p := NewPool()
	p.Add(makeTx("tx1"))
	p.Add(makeTx("tx1")) // duplicate — should be ignored
	if p.Count() != 1 {
		t.Fatalf("expected 1 tx after duplicate add, got %d", p.Count())
	}
}

func TestGetAll(t *testing.T) {
	p := NewPool()
	p.Add(makeTx("tx1"))
	p.Add(makeTx("tx2"))
	all := p.GetAll()
	if len(all) != 2 {
		t.Fatalf("expected 2 txs, got %d", len(all))
	}
}

func TestRemove(t *testing.T) {
	p := NewPool()
	p.Add(makeTx("tx1"))
	p.Add(makeTx("tx2"))
	p.Add(makeTx("tx3"))
	p.Remove([]string{"tx1", "tx3"})
	all := p.GetAll()
	if len(all) != 1 {
		t.Fatalf("expected 1 tx after remove, got %d", len(all))
	}
	if all[0].ID != "tx2" {
		t.Fatalf("expected tx2 to remain, got %s", all[0].ID)
	}
}

func TestClear(t *testing.T) {
	p := NewPool()
	p.Add(makeTx("tx1"))
	p.Add(makeTx("tx2"))
	p.Clear()
	if p.Count() != 0 {
		t.Fatalf("expected 0 txs after clear, got %d", p.Count())
	}
}
