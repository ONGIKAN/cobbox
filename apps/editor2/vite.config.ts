import path from 'node:path';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

const ROOT = import.meta.dirname;

export default defineConfig({
  root: ROOT,
  base: './',
  plugins: [react()],
  resolve: {
    alias: {
      '@cobbox/cobbox2': path.resolve(ROOT, '../../packages/cobbox2/src/index.ts'),
      '@cobbox2/wasm-glue': path.resolve(ROOT, '../../packages/cobbox2/wasm/cobbox_bindings_wasm.js'),
    },
  },
  server: {
    port: 5185,
    strictPort: true,
  },
  build: {
    rollupOptions: {
      input: path.join(ROOT, 'index.html'),
    },
  },
});
