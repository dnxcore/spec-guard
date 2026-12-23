import { defineConfig } from 'vite';

export default defineConfig({
  // Relative paths, so the built page works from any folder.
  base: './',
  server: { host: '127.0.0.1', port: 5173 },
  build: { chunkSizeWarningLimit: 2000 },
});
