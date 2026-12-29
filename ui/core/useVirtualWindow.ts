import { useCallback, useEffect, useState, type RefObject } from 'react';

interface VirtualWindowOptions {
  count: number;
  rowHeight: number;
  overscan?: number;
  threshold?: number;
}

export interface VirtualWindowSlice {
  virtualized: boolean;
  startIndex: number;
  endIndex: number;
  totalHeight: number;
  offsetTop: number;
  clampedScrollTop: number;
}

export interface VirtualWindowRange extends VirtualWindowSlice {
  onScroll: () => void;
}

export function computeVirtualSlice({
  count,
  rowHeight,
  scrollTop,
  viewportHeight,
  overscan = 8,
  threshold = 60,
}: {
  count: number;
  rowHeight: number;
  scrollTop: number;
  viewportHeight: number;
  overscan?: number;
  threshold?: number;
}): VirtualWindowSlice {
  const safeCount = Math.max(0, count);
  const safeViewport = Math.max(rowHeight, viewportHeight);
  const totalHeight = safeCount * rowHeight;
  const virtualized = safeCount > threshold;

  if (!virtualized) {
    return {
      virtualized: false,
      startIndex: 0,
      endIndex: safeCount,
      totalHeight,
      offsetTop: 0,
      clampedScrollTop: 0,
    };
  }

  const maxScrollTop = Math.max(0, totalHeight - safeViewport);
  const clampedScrollTop = Math.min(Math.max(0, scrollTop), maxScrollTop);
  const visibleCount = Math.ceil(safeViewport / rowHeight) + overscan * 2;
  const maxStart = Math.max(0, safeCount - 1);
  const startIndex = Math.min(
    maxStart,
    Math.max(0, Math.floor(clampedScrollTop / rowHeight) - overscan),
  );
  const endIndex = Math.min(safeCount, Math.max(startIndex + 1, startIndex + visibleCount));

  return {
    virtualized: true,
    startIndex,
    endIndex,
    totalHeight,
    offsetTop: startIndex * rowHeight,
    clampedScrollTop,
  };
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

  // Clamp DOM & state scrollTop cleanly whenever filtered list count shrinks
  useEffect(() => {
    const el = containerRef.current;
    const totalHeight = Math.max(0, count) * rowHeight;
    const maxScrollTop = Math.max(0, totalHeight - Math.max(rowHeight, viewportHeight));
    if (el && el.scrollTop > maxScrollTop) {
      el.scrollTop = count <= threshold ? 0 : maxScrollTop;
    }
    setScrollTop((prev) => {
      if (count <= threshold) return 0;
      return prev > maxScrollTop ? maxScrollTop : prev;
    });
  }, [containerRef, count, rowHeight, viewportHeight, threshold]);

  const onScroll = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    setScrollTop(el.scrollTop);
  }, [containerRef]);

  const slice = computeVirtualSlice({
    count,
    rowHeight,
    scrollTop,
    viewportHeight,
    overscan,
    threshold,
  });

  return {
    ...slice,
    onScroll,
  };
}
