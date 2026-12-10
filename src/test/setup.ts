import '@testing-library/jest-dom/vitest';
import { afterEach } from 'vitest';
import { cleanup } from '@testing-library/react';
import { clearMocks } from '@tauri-apps/api/mocks';

// jsdom no implementa estas APIs que usan Radix y Recharts.
class RO { observe() {} unobserve() {} disconnect() {} }
(globalThis as unknown as { ResizeObserver: typeof RO }).ResizeObserver = RO;
if (!window.matchMedia) {
  window.matchMedia = () => ({ matches: false, addEventListener() {}, removeEventListener() {} }) as unknown as MediaQueryList;
}
Element.prototype.scrollIntoView = function () {};
Element.prototype.hasPointerCapture = () => false;

afterEach(() => {
  cleanup();
  clearMocks();
});
