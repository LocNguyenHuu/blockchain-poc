// hooks/useWebSocket.ts — WebSocket connection to the Go node.
//
// Establishes a persistent connection and auto-reconnects on disconnect
// using exponential backoff. The onMessage callback is called for each
// event received. Components use this hook to get live updates without polling.

import { useEffect, useRef, useCallback } from 'react';
import type { WebSocketEvent } from '../types';

interface UseWebSocketOptions {
  onMessage: (event: WebSocketEvent) => void;
  enabled?: boolean;
}

/** Connects to the Go node WebSocket and calls onMessage for each event. */
export function useWebSocket({ onMessage, enabled = true }: UseWebSocketOptions) {
  const wsRef = useRef<WebSocket | null>(null);
  const reconnectTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const reconnectDelayRef = useRef(1000); // Start at 1 second

  const onMessageRef = useRef(onMessage);
  onMessageRef.current = onMessage; // Always use latest callback without re-connecting

  const connect = useCallback(() => {
    if (!enabled) return;

    // Use the same host as the page, but switch protocol to ws(s)
    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const url = `${protocol}//${window.location.host}/api/ws`;

    const ws = new WebSocket(url);
    wsRef.current = ws;

    ws.onopen = () => {
      console.log('WebSocket connected');
      reconnectDelayRef.current = 1000; // Reset backoff on successful connection
    };

    ws.onmessage = (event) => {
      try {
        const parsed = JSON.parse(event.data) as WebSocketEvent;
        onMessageRef.current(parsed);
      } catch (e) {
        console.error('Failed to parse WebSocket message:', e);
      }
    };

    ws.onclose = () => {
      console.log(`WebSocket disconnected, reconnecting in ${reconnectDelayRef.current}ms`);
      // Exponential backoff: 1s, 2s, 4s, 8s, max 30s
      reconnectTimeoutRef.current = setTimeout(() => {
        reconnectDelayRef.current = Math.min(reconnectDelayRef.current * 2, 30000);
        connect();
      }, reconnectDelayRef.current);
    };

    ws.onerror = (error) => {
      console.error('WebSocket error:', error);
      ws.close(); // Triggers onclose which schedules reconnect
    };
  }, [enabled]);

  useEffect(() => {
    connect();

    return () => {
      // Cleanup on unmount
      if (reconnectTimeoutRef.current) {
        clearTimeout(reconnectTimeoutRef.current);
      }
      if (wsRef.current) {
        wsRef.current.onclose = null; // Prevent reconnect attempt on intentional close
        wsRef.current.close();
      }
    };
  }, [connect]);
}
