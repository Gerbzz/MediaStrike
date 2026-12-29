import { useCallback, useEffect, useState, type RefObject } from 'react';

interface VirtualWindowOptions {
  count: number;
  rowHeight: number;
  overscan?: number;
  threshold?: number;
}

export interface VirtualWindowRange {
  virtualized: boolean;
  startIndex: number;
  endIndex: number;
  totalHeight: number;
  offsetTop: number;
  onScroll: () => void;
}

export function useVirtualWindow(
  containerRef: RefObject<HTMLElement | null>,
  { count, rowHeight, overscan = 8, threshold = 60 }: VirtualWindowOptions,
): VirtualWindowRange {
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(480);

  const virtualized = count > threshold;

  useEffect(() => {
    const el = containerRef.current;
    if (!el || !virtualized) return;

    const updateSize = () => {
      setViewportHeight(el.clientHeight || 480);
    };
    updateSize();

    if (typeof ResizeObserver !== 'undefined') {
      const ro = new ResizeObserver(updateSize);
      ro.observe(el);
      return () => ro.disconnect();
    }
    window.addEventListener('resize', updateSize);
    return () => window.removeEventListener('resize', updateSize);
  }, [containerRef, virtualized]);

  const onScroll = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    setScrollTop(el.scrollTop);
  }, [containerRef]);

  if (!virtualized) {
    return {
      virtualized: false,
      startIndex: 0,
      endIndex: count,
      totalHeight: count * rowHeight,
      offsetTop: 0,
      onScroll,
    };
  }

  const startIndex = Math.max(0, Math.floor(scrollTop / rowHeight) - overscan);
  const visibleCount = Math.ceil(viewportHeight / rowHeight) + overscan * 2;
  const endIndex = Math.min(count, startIndex + visibleCount);

  return {
    virtualized: true,
    startIndex,
    endIndex,
    totalHeight: count * rowHeight,
    offsetTop: startIndex * rowHeight,
    onScroll,
  };
}
