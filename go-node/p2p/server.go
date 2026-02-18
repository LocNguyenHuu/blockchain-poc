// p2p/server.go — TCP server that accepts incoming connections from other Go nodes.
//
// When a new peer connects, a Peer is created and its ReadLoop is started in a goroutine.
// The GossipManager is responsible for handling the messages received from each peer.

package p2p

import (
	"log"
	"net"
)

// TCPServer listens for incoming peer connections on a TCP port.
type TCPServer struct {
	addr    string
	manager *GossipManager
}

// NewTCPServer creates a TCP server that will hand connections to the gossip manager.
func NewTCPServer(addr string, manager *GossipManager) *TCPServer {
	return &TCPServer{
		addr:    addr,
		manager: manager,
	}
}

// Listen starts accepting incoming TCP connections.
// This method blocks indefinitely; run it in a goroutine.
func (s *TCPServer) Listen() {
	listener, err := net.Listen("tcp", s.addr)
	if err != nil {
		log.Fatalf("p2p: failed to listen on %s: %v", s.addr, err)
	}
	defer listener.Close()

	log.Printf("p2p: TCP server listening on %s", s.addr)

	for {
		conn, err := listener.Accept()
		if err != nil {
			log.Printf("p2p: accept error: %v", err)
			continue
		}

		// Use the remote address as the peer identifier
		remoteAddr := conn.RemoteAddr().String()
		log.Printf("p2p: new peer connected from %s", remoteAddr)

		peer := NewPeer(conn, remoteAddr)
		s.manager.AddPeer(peer)

		// Handle this peer's messages in a separate goroutine
		go func(p *Peer) {
			p.ReadLoop(s.manager.HandleMessage)
			s.manager.RemovePeer(p)
			log.Printf("p2p: peer %s removed", p.Address)
		}(peer)
	}
}
